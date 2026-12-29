//! Backlogs on disk for the tests of the reading and changing commands.

use std::fs;

use crate::shared::infra::projects::Project;
use crate::shared::infra::store::testdir::TestDir;

/// A todo with a plan and keys spai does not know, in the order the writer uses.
pub(crate) const OLD: &str = "---\ntype: Todo\ntitle: \"Old one\"\ntimestamp: 2026-11-01 10:00:00\nstatus: todo\ntags: [a, b]\nfacets:\n  priority: high\nspai_symbol: '.'\narea: Notes\nnotes_unid: ABC123\n---\n\n# SPAI-001: Old one\n\n. Old one !high :a:b:\n\n## Plán\n- [x] one\n- [ ] two\n";
pub(crate) const OLD_FILE: &str = "2026-11-01-SPAI-001-old-one.md";

/// An idea with a Czech title.
pub(crate) const NEW: &str = "---\ntype: Idea\ntitle: \"New one\"\ntimestamp: 2026-11-05 10:00:00\nstatus: idea\nlang: en\ntitle_cs: \"Nová\"\nspai_symbol: '?'\n---\n\n# SPAI-002: New one\n\n? New one\n";
pub(crate) const NEW_FILE: &str = "2026-11-05-SPAI-002-new-one.md";

/// A finished todo.
pub(crate) const DONE: &str = "---\ntype: Todo\ntitle: \"Third\"\ntimestamp: 2026-11-03 10:00:00\nstatus: done\ntags: [b]\nspai_symbol: 'x'\n---\n\n# SPAI-003: Third\n\nx Third :b:\n";
pub(crate) const DONE_FILE: &str = "2026-11-03-SPAI-003-third.md";

/// A project folder `name` with a git marker and the given backlog files.
pub(crate) fn project(t: &TestDir, name: &str, files: &[(&str, &str)]) -> Project {
    let root = t.path().join(name);
    let dir = root.join("docs/spai");
    fs::create_dir_all(root.join(".git")).expect("git");
    fs::create_dir_all(&dir).expect("dir");
    for (file, text) in files {
        fs::write(dir.join(file), text).expect("write");
    }
    Project {
        name: name.to_string(),
        root,
        spai_dir: dir,
    }
}
