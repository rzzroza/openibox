use openibox::opencode::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn reads_json_provider_and_providers_shapes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("opencode.json");
    std::fs::write(
        &p,
        r#"{"provider":{"9router":{"options":{"baseURL":"https://a.example/v1"}}}}"#,
    )
    .unwrap();
    assert_eq!(
        opencode_base(std::slice::from_ref(&p)),
        "https://a.example/v1"
    );

    std::fs::write(
        &p,
        r#"{"providers":{"9router":{"settings":{"baseURL":"https://b.example/v1"}}}}"#,
    )
    .unwrap();
    assert_eq!(
        opencode_base(std::slice::from_ref(&p)),
        "https://b.example/v1"
    );
}

#[test]
fn reads_jsonc_with_comments_and_trailing_commas() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("opencode.jsonc");
    std::fs::write(
        &p,
        "// top comment\n{\n  /* block */\n  \"provider\": {\n    \"9router\": {\n      \"options\": {\n        \"baseURL\": \"https://c.example/v1\",\n      },\n    },\n  },\n}\n",
    )
    .unwrap();
    assert_eq!(opencode_base(&[p]), "https://c.example/v1");
}

#[test]
fn updates_json_atomically_and_preserves_other_keys_and_mode() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("opencode.json");
    std::fs::write(
        &p,
        r#"{"provider":{"9router":{"options":{"baseURL":"https://old","apiKey":"k"}}},"theme":"dark"}"#,
    )
    .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
    let res = set_base_url(std::slice::from_ref(&p), "https://new/v1").unwrap();
    assert_eq!(res.updated, vec![p.clone()]);
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    assert_eq!(
        v["provider"]["9router"]["options"]["baseURL"],
        "https://new/v1"
    );
    assert_eq!(v["provider"]["9router"]["options"]["apiKey"], "k");
    assert_eq!(v["theme"], "dark");
    let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
    let bak = dir.path().join("opencode.json.bak");
    assert!(bak.exists());
    assert!(std::fs::read_to_string(&bak)
        .unwrap()
        .contains("https://old"));
    let bmode = std::fs::metadata(&bak).unwrap().permissions().mode() & 0o777;
    assert_eq!(bmode, 0o600);
}

#[test]
fn patches_jsonc_preserving_comments_and_inserts_missing_baseurl() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("opencode.jsonc");
    let original = "// keep me\n{\n  \"providers\": {\n    \"9router\": {\n      \"settings\": {\n        \"baseURL\": \"https://old/v1\", // inline\n      },\n    },\n  },\n}\n";
    std::fs::write(&p, original).unwrap();
    set_base_url(std::slice::from_ref(&p), "https://new/v1").unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(out.contains("// keep me"));
    assert!(out.contains("// inline"));
    assert!(out.contains("\"baseURL\": \"https://new/v1\""));
    assert!(!out.contains("https://old/v1"));
    assert_eq!(opencode_base(std::slice::from_ref(&p)), "https://new/v1");

    // no baseURL yet: insert into options object
    let p2 = dir.path().join("opencode2.jsonc");
    std::fs::write(
        &p2,
        "// c\n{\"provider\":{\"9router\":{\"options\":{\"apiKey\":\"x\"}}}}\n",
    )
    .unwrap();
    set_base_url(std::slice::from_ref(&p2), "https://ins/v1").unwrap();
    let out2 = std::fs::read_to_string(&p2).unwrap();
    assert!(out2.contains("// c"));
    assert_eq!(opencode_base(&[p2]), "https://ins/v1");
}

#[test]
fn reports_invalid_json_and_missing_provider() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "{not json").unwrap();
    assert_eq!(opencode_base(std::slice::from_ref(&bad)), "");
    assert!(set_base_url(&[bad], "https://x/v1").is_err());

    let noprov = dir.path().join("noprov.json");
    std::fs::write(&noprov, r#"{"provider":{"other":{}}}"#).unwrap();
    assert_eq!(opencode_base(std::slice::from_ref(&noprov)), "");
    assert!(set_base_url(&[noprov], "https://x/v1").is_err());
}
