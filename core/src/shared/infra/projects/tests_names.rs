use std::path::PathBuf;

use super::names::find_by_name;
use super::*;

fn project(name: &str, root: &str) -> Project {
    Project {
        name: name.to_string(),
        root: PathBuf::from(root),
        spai_dir: PathBuf::from(root).join("docs/spai"),
    }
}

fn listed(name: &str, root: &str) -> Listed {
    Listed {
        project: project(name, root),
        sources: vec![],
    }
}

#[test]
fn colliding_names_get_the_parent_folder_and_others_stay() {
    let mut list = vec![
        listed("plugins", "/d/pi/plugins"),
        listed("solo", "/d/pi/solo"),
        listed("Plugins", "/d/herdr/plugins"),
        listed("same", "/d/x/same"),
        listed("same", "/e/x/same"),
    ];
    names::make_unique(&mut list);
    let names: Vec<&str> = list.iter().map(|l| l.project.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "plugins (pi)",
            "solo",
            "Plugins (herdr)",
            "same (x)",
            "same (x)"
        ]
    );
}

#[test]
fn find_by_name_prefers_the_exact_name_then_the_bare_one() {
    let all = vec![
        project("plugins (pi)", "/d/pi/plugins"),
        project("plugins (herdr)", "/d/herdr/plugins"),
        project("alpha (beta)", "/d/beta/alpha"),
        project("solo", "/d/solo"),
    ];
    let name = |w: &str| find_by_name(&all, w).map(|p| p.map(|p| p.name.as_str()));
    assert_eq!(name("PLUGINS (herdr)"), Ok(Some("plugins (herdr)")));
    assert_eq!(name("solo"), Ok(Some("solo")));
    assert_eq!(
        name("alpha"),
        Ok(Some("alpha (beta)")),
        "a bare name that is unique"
    );
    assert_eq!(name("nothing"), Ok(None));
    let err = name("plugins").expect_err("ambiguous");
    assert!(
        err.contains("/d/pi/plugins") && err.contains("/d/herdr/plugins"),
        "{err}"
    );
}
