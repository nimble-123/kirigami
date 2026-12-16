//! Whether a declaration is used: the resolution across files and objects
//! that `unused_variables` and `unused_types` share. A file's own
//! [`Symbols`] resolve local names; this module resolves the free ones.

use kirigami_semantic::symbols::{Context, Decl, Owner, Symbols, closure, find_class, inherits};
use kirigami_semantic::{FileId, Registry};
use std::collections::HashSet;

/// The view of one file on the code it shares names with.
pub struct View<'r> {
    pub registry: &'r Registry,
    /// [`closure`] of the file.
    pub files: Vec<FileId>,
    /// The attribute names of the classes of the closure, by class.
    attributes: Vec<(String, HashSet<&'r str>)>,
    macro_words: HashSet<&'r str>,
}

impl<'r> View<'r> {
    pub fn new(registry: &'r Registry, file: FileId) -> View<'r> {
        let files = closure(registry, file);
        let mut attributes: Vec<(String, HashSet<&str>)> = Vec::new();
        let mut macro_words = HashSet::new();
        for f in &files {
            let syms = &registry.info(*f).symbols;
            macro_words.extend(syms.macro_words.iter().map(String::as_str));
            for d in &syms.decls {
                if let Owner::Member {
                    class,
                    method: None,
                    interface: false,
                } = &d.owner
                {
                    match attributes.iter_mut().find(|(c, _)| c == class) {
                        Some((_, set)) => {
                            set.insert(&d.name);
                        }
                        None => attributes.push((class.clone(), HashSet::from([d.name.as_str()]))),
                    }
                }
            }
        }
        View {
            registry,
            files,
            attributes,
            macro_words,
        }
    }

    fn syms(&self) -> impl Iterator<Item = &'r Symbols> + '_ {
        self.files.iter().map(|f| &self.registry.info(*f).symbols)
    }

    /// Whether any file of the closure has a syntax error.
    pub fn has_syntax_errors(&self) -> bool {
        self.files
            .iter()
            .any(|f| self.registry.info(*f).syntax_errors)
    }

    fn has_attribute(&self, class: &str, name: &str) -> bool {
        let mut c = class.to_string();
        for _ in 0..32 {
            if self
                .attributes
                .iter()
                .any(|(x, set)| *x == c && set.contains(name))
            {
                return true;
            }
            match find_class(self.registry, &self.files, &c).and_then(|d| d.superclass.clone()) {
                Some(s) => c = s.to_ascii_uppercase(),
                None => return false,
            }
        }
        false
    }

    /// Whether the closure implements method `method` of class `class` (or
    /// a subclass of the closure redefines it).
    pub fn implements(&self, class: &str, method: &str, interface: bool) -> bool {
        if interface {
            let full = format!("{class}~{method}");
            return self.files.iter().any(|f| {
                self.registry
                    .info(*f)
                    .implementations
                    .iter()
                    .any(|i| i.methods.iter().any(|m| m.is(&full)))
            });
        }
        self.files.iter().any(|f| {
            self.registry.info(*f).implementations.iter().any(|i| {
                i.methods.iter().any(|m| m.is(method))
                    && inherits(self.registry, &self.files, &i.name.name, class)
            })
        })
    }

    /// Whether a free name in a class `d` of `files` may resolve to a member
    /// of class `class`.
    fn member_seen(&self, files: &[FileId], class: &str, method: Option<&str>, name: &str) -> bool {
        files.iter().any(|f| {
            self.registry
                .info(*f)
                .symbols
                .free
                .iter()
                .any(|(place, names)| {
                    let Context::Class(d) = &place.context else {
                        return false;
                    };
                    names.contains(name)
                        && method.is_none_or(|m| place.procedure.as_deref() == Some(m))
                        && inherits(self.registry, files, d, class)
                })
        })
    }

    /// Whether `->name`, `=>name` or `~name` may mean a member of `class`:
    /// project-wide for global classes, in the closure for local ones.
    fn component_seen(&self, class: &str, name: &str) -> bool {
        let fits = |base: &String| {
            base.is_empty()
                || inherits(self.registry, &self.files, base, class)
                || inherits(self.registry, &self.files, class, base)
        };
        if self.registry.find("CLAS", class).is_some()
            || self.registry.find("INTF", class).is_some()
        {
            self.registry.files_mentioning(name).any(|f| {
                self.registry
                    .info(f)
                    .symbols
                    .components
                    .iter()
                    .any(|(b, n)| n == name && fits(b))
            })
        } else {
            self.syms()
                .any(|s| s.components.iter().any(|(b, n)| n == name && fits(b)))
        }
    }

    /// Whether a declaration that is not local is used; `type_pool` for
    /// the declarations of a type pool, which every program sees.
    pub fn is_used_in(&self, decl: &Decl, type_pool: bool) -> bool {
        if type_pool && decl.owner == Owner::Global {
            let key = decl.key();
            return self.registry.files_mentioning(&key).any(|f| {
                self.registry
                    .info(f)
                    .symbols
                    .free
                    .values()
                    .any(|names| names.contains(&key))
            });
        }
        self.is_used(decl)
    }

    /// Whether a declaration that is not local is used.
    pub fn is_used(&self, decl: &Decl) -> bool {
        if decl.owner == Owner::Local {
            return decl.used;
        }
        if self.macro_words.contains(decl.name.as_str()) {
            return true;
        }
        let key = decl.key();
        let name = key.as_str();
        match &decl.owner {
            Owner::Local => decl.used,
            Owner::Global => self.syms().any(|s| {
                s.free.iter().any(|(place, names)| {
                    names.contains(name)
                        && match &place.context {
                            Context::Class(c) => !self.has_attribute(c, name),
                            _ => true,
                        }
                })
            }),
            Owner::Member { class, method, .. } if decl.returning => {
                let mut plain = decl.clone();
                plain.returning = false;
                plain.name = kirigami_semantic::symbols::RETURNING.to_string();
                self.is_used(&plain) || {
                    plain.name = decl.name.clone();
                    let _ = (class, method);
                    self.is_used(&plain)
                }
            }
            Owner::Member {
                class,
                method,
                interface: true,
            } => {
                if method.is_none() && self.component_seen(class, name) {
                    return true;
                }
                let full = method.as_ref().map(|m| format!("{class}~{m}"));
                self.syms().any(|s| {
                    s.free.iter().any(|(place, names)| {
                        names.contains(name)
                            && match &full {
                                None => place.context == Context::Interface(class.clone()),
                                Some(f) => place.procedure.as_deref() == Some(f.as_str()),
                            }
                    })
                })
            }
            Owner::Member { class, method, .. } => {
                if method.is_none() && self.component_seen(class, name) {
                    return true;
                }
                if self.member_seen(&self.files, class, method.as_deref(), name) {
                    return true;
                }
                // a global class: also its subclasses in other objects
                if self.registry.find("CLAS", class).is_none() {
                    return false;
                }
                self.registry.files_mentioning(name).any(|f| {
                    let syms = &self.registry.info(f).symbols;
                    syms.free.iter().any(|(place, names)| {
                        let Context::Class(d) = &place.context else {
                            return false;
                        };
                        names.contains(name)
                            && method
                                .as_deref()
                                .is_none_or(|m| place.procedure.as_deref() == Some(m))
                            && {
                                let files = self
                                    .registry
                                    .object_of(f)
                                    .map(|o| self.registry.object(o).files.clone())
                                    .unwrap_or_default();
                                inherits(self.registry, &files, d, class)
                            }
                    })
                })
            }
        }
    }
}
