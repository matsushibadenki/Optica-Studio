use serde_json::{json, Value};
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn stdio_round_trip() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_optica-cli"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (i, (method, params)) in [
        ("initialize", json!({"protocolVersion":"2025-06-18"})),
        ("tools/list", json!({})),
        ("tools/call", json!({"name":"get_system"})),
        (
            "tools/call",
            json!({"name":"update_surface","arguments":{"id":1,"field":"front/radius","value":1}}),
        ),
        ("tools/call", json!({"name":"get_system"})),
        (
            "tools/call",
            json!({"name":"analyze_tolerance","arguments":{"mm":0.02,"runs":10,"seed":24}}),
        ),
        ("tools/call", json!({"name":"calculate_psf"})),
    ]
    .into_iter()
    .enumerate()
    {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":i,"method":method,"params":params})
        )
        .unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let rows: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows[0]["result"]["protocolVersion"], "2025-06-18");
    assert!(rows[1]["result"]["tools"].as_array().unwrap().len() >= 18);
    assert_eq!(rows[3]["result"]["isError"], true);
    assert_eq!(rows[2]["result"], rows[4]["result"]);
    for i in [5, 6] {
        assert_eq!(rows[i]["result"]["isError"], false)
    }
}
