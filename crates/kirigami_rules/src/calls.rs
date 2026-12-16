//! Method calls: the method a call names and its parameters.

use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::{FileTyper, place_of};
use kirigami_semantic::info::ParamDirection;
use kirigami_semantic::symbols::{Context as PlaceContext, Decl};
use kirigami_semantic::types::Type;

/// A parameter of a method definition.
pub struct Param<'r> {
    /// In upper case, without `!`.
    pub name: String,
    pub direction: ParamDirection,
    pub by_value: bool,
    pub optional: bool,
    pub decl: &'r Decl,
}

/// The parameters of a method and its preferred parameter.
pub struct Signature<'r> {
    pub params: Vec<Param<'r>>,
    pub preferred: Option<String>,
}

impl Signature<'_> {
    /// The importing parameter a single actual parameter without name goes to.
    pub fn default_importing(&self) -> Option<&Param<'_>> {
        let importing: Vec<&Param<'_>> = self
            .params
            .iter()
            .filter(|p| p.direction == ParamDirection::Importing)
            .collect();
        match importing.as_slice() {
            [] => None,
            [one] => Some(one),
            _ => {
                if let Some(p) = &self.preferred {
                    return importing.into_iter().find(|i| &i.name == p);
                }
                let required: Vec<&Param<'_>> =
                    importing.into_iter().filter(|p| !p.optional).collect();
                match required.as_slice() {
                    [one] => Some(one),
                    _ => None,
                }
            }
        }
    }

    pub fn find(&self, name: &str, direction: ParamDirection) -> Option<&Param<'_>> {
        let name = name.trim_start_matches('!').to_ascii_uppercase();
        self.params
            .iter()
            .find(|p| p.direction == direction && p.name == name)
    }
}

/// The parameters of `class=>method`, as defined.
pub fn signature<'r>(ft: &FileTyper<'_, 'r>, class: &str, method: &str) -> Option<Signature<'r>> {
    let decls = ft.typer.method_parameters(class, method)?;
    let mut params = Vec::new();
    let mut preferred = None;
    for (fid, d) in decls {
        let info = ft.typer.registry.info(fid);
        for m in info
            .classes
            .iter()
            .flat_map(|c| c.methods.iter())
            .chain(info.interfaces.iter().flat_map(|i| i.methods.iter()))
        {
            if let Some(mp) = m.parameters.iter().find(|mp| mp.name.span == d.span) {
                if m.preferred.is_some() {
                    preferred.clone_from(&m.preferred);
                }
                params.push(Param {
                    name: d.name.trim_start_matches('!').to_string(),
                    direction: mp.direction,
                    by_value: mp.by_value,
                    optional: mp.optional,
                    decl: d,
                });
                break;
            }
        }
    }
    Some(Signature { params, preferred })
}

/// The class and method a call `path( args )` names: `m(`, `me->m(`,
/// `ref->m(` or `class=>m(`.
pub fn called_method(
    ft: &FileTyper<'_, '_>,
    path: &SyntaxNode,
    args: &SyntaxNode,
) -> Option<(String, String)> {
    let mut tokens: Vec<SyntaxToken> = Vec::new();
    for e in path
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
    {
        match e {
            NodeOrToken::Token(t) => tokens.push(t),
            NodeOrToken::Node(n) if &n == args => break,
            NodeOrToken::Node(_) => return None,
        }
    }
    let current = || match &place_of(path).context {
        PlaceContext::Class(c) => Some(c.to_string()),
        _ => None,
    };
    let upper = |t: &SyntaxToken| t.text().to_ascii_uppercase();
    match tokens.as_slice() {
        [m] if m.kind() == K::Ident => Some((current()?, upper(m))),
        [v, sep, m] if sep.text() == "->" => {
            if v.text().eq_ignore_ascii_case("ME") {
                return Some((current()?, upper(m)));
            }
            match ft.variable(v.text(), path) {
                Type::ObjectRef(c) => Some((c.to_string(), upper(m))),
                _ => None,
            }
        }
        [c, sep, m] if sep.text() == "=>" => Some((upper(c), upper(m))),
        _ => None,
    }
}

/// The actual parameters of a method call argument list: the formal
/// parameter name as written (`None` for a single unnamed argument), the
/// keyword of its group (`EXPORTING` without one) and the value.
pub fn arguments(args: &SyntaxNode) -> Vec<(Option<String>, String, SyntaxNode)> {
    let mut out = Vec::new();
    let named =
        |arg: &SyntaxNode, group: &str, out: &mut Vec<(Option<String>, String, SyntaxNode)>| {
            let name = arg.first_token().map(|t| t.text().to_string());
            if let Some(value) = arg.children().last() {
                out.push((name, group.to_string(), value));
            }
        };
    let children: Vec<SyntaxNode> = args.children().collect();
    for c in &children {
        match c.kind() {
            K::NamedArg => named(c, "EXPORTING", &mut out),
            K::ParamGroup => {
                let group = c
                    .first_token()
                    .map(|t| t.text().to_ascii_uppercase())
                    .unwrap_or_default();
                for arg in c.children().filter(|a| a.kind() == K::NamedArg) {
                    named(&arg, &group, &mut out);
                }
            }
            _ if children.len() == 1 => out.push((None, "EXPORTING".to_string(), c.clone())),
            _ => {}
        }
    }
    out
}
