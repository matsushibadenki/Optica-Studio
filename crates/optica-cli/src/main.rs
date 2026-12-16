use optica::{studio::*, *};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn tools() -> Value {
    let mut out = vec![];
    let mut add = |name: &str, desc: &str, props: Value, required: &[&str]| {
        out.push(json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}))
    };
    for (name, desc) in [
        (
            "get_system",
            "Read active prescription, mm, degrees and measured performance",
        ),
        ("get_schema", "Get prescription JSON schema"),
        (
            "list_snippets",
            "List historical lens studies and their patent sources",
        ),
        ("add_lens", "Append a positive lens with two new surfaces"),
        (
            "search_materials",
            "List glasses, refractive indices and Abbe numbers",
        ),
        (
            "calculate_mtf",
            "Meridional geometric MTF in lp/mm, by wavelength",
        ),
        (
            "calculate_psf",
            "Axial scalar d-line PSF, [radius_um, intensity]",
        ),
        ("analyze_aberrations", "Spots, longitudinal color and MTF"),
        (
            "calculate_sensitivity",
            "Central differences of EFL with respect to each radius",
        ),
        (
            "trace_rays",
            "Trace a meridional fan at the selected field in mm",
        ),
        ("rollback_design", "Undo the latest committed change"),
        ("redo_design", "Redo the last undo"),
    ] {
        add(name, desc, json!({}), &[])
    }
    add("analyze_tolerance","Uniform +/- mm on non-planar radii, thicknesses and gaps. Fixed image plane. Up to 1000 trials.",json!({"mm":{"type":"number","minimum":0,"maximum":2},"runs":{"type":"integer","minimum":1,"maximum":1000},"seed":{"type":"integer","minimum":0}}),&["mm","runs","seed"]);
    add(
        "get_snippet",
        "Read an editable historical lens study with its source. Uses modern glasses and a normalized focal length.",
        json!({"id":{"enum":LENS_SNIPPETS.iter().map(|snippet| snippet.id).collect::<Vec<_>>()}}),
        &["id"],
    );
    add(
        "create_system",
        "Load a singlet, doublet or triplet",
        json!({"count":{"type":"integer","minimum":1,"maximum":3}}),
        &["count"],
    );
    for name in ["commit_design", "validate_design", "compare_designs"] {
        add(name,"Use a complete document from get_system. Only commit_design changes the active design.",json!({"doc":{"type":"object"}}),&["doc"])
    }
    add(
        "update_surface",
        "Edit a surface or lens by persistent lens ID",
        json!({"id":{"type":"integer"},"field":{"enum":["front/radius","rear/radius","front/conic","rear/conic","front/a4","rear/a4","thickness","gap","diameter","glass"]},"value":{"type":["number","string"]}}),
        &["id", "field", "value"],
    );
    add(
        "optimize_system",
        "Return optimized prescription without committing it",
        json!({"focal_length":{"type":"number"},"f_number":{"type":"number"}}),
        &["focal_length", "f_number"],
    );
    add(
        "explore_designs",
        "Compare forms and glasses. Example: 50 mm f/2.8, 3 elements",
        json!({"prompt":{"type":"string"}}),
        &["prompt"],
    );
    json!({"tools":out})
}
fn call(s: &mut Studio, name: &str, a: &Value) -> Answer<Value> {
    let d = &s.doc;
    match name {
        "get_system" => return Ok(json!({"doc":d,"metrics":s.analysis.metrics})),
        "get_schema" => return Ok(schema()),
        "list_snippets" => return Ok(json!(LENS_SNIPPETS)),
        "get_snippet" => {
            let snippet = lens_snippet(a["id"].as_str().ok_or("id")?)?;
            return Ok(json!({"snippet": snippet, "doc": snippet.document()?}));
        }
        "create_system" => s.dispatch(Action::Preset {
            count: a["count"].as_u64().ok_or("count")? as usize,
        })?,
        "add_lens" => s.dispatch(Action::Add)?,
        "rollback_design" => s.dispatch(Action::Undo)?,
        "redo_design" => s.dispatch(Action::Redo)?,
        "update_surface" => s.dispatch(Action::Edit {
            id: a["id"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("id")?,
            field: a["field"].as_str().ok_or("field")?.into(),
            value: a["value"].clone(),
        })?,
        "search_materials" => return Ok(catalog()),
        "calculate_psf" => return Ok(json!(d.psf(D)?)),
        "calculate_mtf" => {
            return Ok(
                json!({"limit_lp_mm":s.analysis.limit,"waves_nm":WAVES,"mtf":s.analysis.mtf}),
            )
        }
        "analyze_tolerance" => {
            return d.tolerance(
                a["mm"].as_f64().ok_or("mm")?,
                a["runs"].as_u64().ok_or("runs")? as usize,
                a["seed"].as_u64().ok_or("seed")?,
            )
        }
        "calculate_sensitivity" => return Ok(json!(d.sensitivity())),
        "analyze_aberrations" => return Ok(json!(s.analysis)),
        "optimize_system" => {
            return Ok(json!(d.optimize(
                serde_json::from_value(a.clone()).map_err(|_| "target")?
            )?))
        }
        "explore_designs" => return Ok(json!(explore(a["prompt"].as_str().ok_or("prompt")?)?)),
        "trace_rays" => {
            let mut rays = vec![];
            for (_, nm) in d.waves() {
                for j in -8..=8 {
                    let y = j as f64 * d.pupil_mm / 16.;
                    let ray = d.trace(0., y, d.field_deg, nm, true);
                    rays.push(json!({"nm":nm,"y":y,"sensor":ray.as_ref().map(|r|r.at(d.image())),"ray":ray}))
                }
            }
            return Ok(json!(rays));
        }
        "validate_design" | "commit_design" | "compare_designs" => {
            let doc: Document =
                serde_json::from_value(a["doc"].clone()).map_err(|e| e.to_string())?;
            doc.validate()?;
            if name != "commit_design" {
                return Ok(
                    json!({"valid":true,"current":s.analysis.metrics,"proposed":doc.analyze().metrics}),
                );
            }
            s.commit(doc)?
        }
        _ => return Err("unknown tool".into()),
    }
    call(s, "get_system", &Value::Null)
}
fn mcp(s: &mut Studio, msg: &Value) -> Value {
    let id = &msg["id"];
    let p = &msg["params"];
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"optica","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => {
            let v = call(s, p["name"].as_str().unwrap_or(""), &p["arguments"]);
            let error = v.is_err();
            let content = v.map(|d| d.to_string()).unwrap_or_else(|e| e);
            json!({"isError":error,"content":[{"type":"text","text":content}]})
        }
        _ => {
            return json!({"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found"},"id":id})
        }
    };
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
fn preview(s: &mut Studio, m: &Value) -> Answer<Value> {
    match m["cmd"].as_str() {
        Some("snapshot") => Ok(s.snapshot()),
        Some("dispatch") => {
            s.dispatch(serde_json::from_value(m["action"].clone()).map_err(|e| e.to_string())?)?;
            Ok(Value::Null)
        }
        Some("draw") | Some("svg") => {
            let spec = if m["cmd"] == "draw" { &m["spec"] } else { m };
            let scene = s.scene_preview(
                spec["w"].as_f64().ok_or("width")?,
                spec["h"].as_f64().ok_or("height")?,
                if spec["preview"].is_null() {
                    None
                } else {
                    Some(serde_json::from_value(spec["preview"].clone()).map_err(|_| "preview")?)
                },
            );
            if m["cmd"] == "svg" {
                Ok(json!(scene.editor_svg()))
            } else {
                Ok(json!({"layout":scene.layout,"native":false}))
            }
        }
        Some("export") => Ok(json!(s.export(m["kind"].as_str().ok_or("kind")?)?)),
        _ => Err("command".into()),
    }
}
fn main() {
    let mut s = Studio::default();
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == "schema" {
        println!("{}", serde_json::to_string_pretty(&schema()).unwrap());
        return;
    }
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(v) if mode == "mcp" => {
                if v.get("id").is_none() {
                    continue;
                }
                mcp(&mut s, &v)
            }
            Ok(v) => match if mode == "preview" {
                preview(&mut s, &v)
            } else {
                call(&mut s, v["name"].as_str().unwrap_or(""), &v["arguments"])
            } {
                Ok(result) => json!({"result":result}),
                Err(error) => json!({"error":error}),
            },
            Err(_) => {
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            }
        };
        if writeln!(io::stdout().lock(), "{reply}").is_err() {
            break;
        }
    }
}
