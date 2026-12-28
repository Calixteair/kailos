//! `--json` output never depends on the language (SPEC-0007/AC-8).

mod common;

use common::{kailos, repo_locale};
use kailos::i18n::Lang;

// verifies: SPEC-0007/AC-8
#[test]
fn msg_has_no_json_mode() {
    // Stand-in until `kailos link --json` exists (SPEC-0011): `msg` never speaks JSON.
    for lang in [Lang::En, Lang::Fr] {
        let out = kailos(&repo_locale(), lang, &["msg", "x", "--json"]);
        assert_eq!(out.code, 2);
        assert!(out.stdout.is_empty());
    }
}
