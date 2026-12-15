//! Generated objects that a run does not check (`[skip_generated]`), found
//! as abaplint finds them: by name and superclass, by the class category
//! and proxy flag in the metadata, and by the function groups of
//! maintenance views.

use crate::config::SkipGenerated;
use kirigami_semantic::{FileInfo, ObjectId, Registry};
use std::collections::HashSet;

const PERSISTENT: &str = "10";
const PERSISTENT_FACTORY: &str = "11";

/// The project objects to skip.
pub(crate) fn skipped(registry: &Registry, skip: SkipGenerated) -> HashSet<ObjectId> {
    let mut out = HashSet::new();
    let infos = |id: ObjectId| registry.files_of(id).map(|(_, i)| i);
    let category = |id: ObjectId| infos(id).find_map(|i| i.class_category.clone());
    let areas: HashSet<String> = if skip.function_groups {
        registry
            .objects()
            .iter()
            .enumerate()
            .filter(|(_, o)| o.object_type == "TOBJ")
            .flat_map(|(id, _)| infos(id).filter_map(|i| i.maintenance_area.clone()))
            .collect()
    } else {
        HashSet::new()
    };
    for (id, object) in registry.objects().iter().enumerate() {
        if object.dependency {
            continue;
        }
        let proxy = || infos(id).any(|i| i.proxy);
        let generated = match object.object_type.as_str() {
            "CLAS" => {
                let superclass = superclass(infos(id), &object.name);
                (skip.gateway_classes && gateway(&object.name, superclass.as_deref()))
                    || (skip.persistent_classes
                        && (matches!(
                            category(id).as_deref(),
                            Some(PERSISTENT | PERSISTENT_FACTORY)
                        ) || superclass
                            .and_then(|s| registry.find("CLAS", &s))
                            .and_then(category)
                            .is_some_and(|c| c == PERSISTENT_FACTORY)))
                    || (skip.proxy_classes && proxy())
            }
            "INTF" => {
                (skip.proxy_interfaces && proxy())
                    || (skip.bopf_interfaces
                        && infos(id).any(|i| {
                            i.interface(&object.name).is_some_and(|d| {
                                d.interfaces
                                    .iter()
                                    .any(|n| n.eq_ignore_ascii_case("/BOBF/IF_LIB_CONSTANTS"))
                            })
                        }))
            }
            "FUGR" => areas.contains(&object.name),
            _ => false,
        };
        if generated {
            out.insert(id);
        }
    }
    out
}

/// The superclass of the global class `name`, in upper case.
fn superclass<'a>(mut infos: impl Iterator<Item = &'a FileInfo>, name: &str) -> Option<String> {
    infos.find_map(|i| {
        i.class(name)
            .and_then(|c| c.superclass.as_ref())
            .map(|s| s.to_ascii_uppercase())
    })
}

fn gateway(name: &str, superclass: Option<&str>) -> bool {
    let upper = name.to_ascii_uppercase();
    match superclass {
        Some("/IWBEP/CL_MGW_PUSH_ABS_MODEL") => upper.ends_with("_MPC"),
        Some("/IWBEP/CL_MGW_PUSH_ABS_DATA") => upper.ends_with("_DPC"),
        Some("CL_SADL_GTK_EXPOSURE_MPC") => true,
        _ => false,
    }
}
