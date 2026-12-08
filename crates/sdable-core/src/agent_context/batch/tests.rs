#![cfg(test)]
use super::*;
use crate::session_context::ContextDocument;

fn assembly(count: usize, body: &str) -> AgentContextAssembly {
    let mut facts = super::super::tests::facts();
    facts.semantic_documents = (0..count)
        .map(|i| ContextDocument {
            kind: "spec".into(),
            key: format!("{i:04}"),
            path: String::new(),
            content: format!("{i}:{body}"),
        })
        .collect();
    AgentContextAssembly::new(&facts).unwrap()
}

fn requests(assembly: &AgentContextAssembly) -> Vec<MaterialReadRequest> {
    assembly
        .materials
        .values()
        .map(|(entry, _)| MaterialReadRequest {
            reference: entry.reference.clone(),
            version: entry.version.clone(),
            offset: 0,
        })
        .collect()
}

#[test]
fn batch_catalog_reduces_three_pages_to_one_and_rejects_changed_version() {
    let a = assembly(120, "body");
    let all = a
        .read_batch(&BatchContextRequest::Index {
            version: None,
            offset: 0,
        })
        .unwrap();
    assert_eq!(all["items"].as_array().unwrap().len(), 120);
    assert!(all["nextOffset"].is_null());
    assert_eq!(a.index(0).unwrap()["items"].as_array().unwrap().len(), 40);
    assert_eq!(all["version"], a.index(0).unwrap()["version"]);
    let changed = assembly(121, "body");
    assert!(
        changed
            .read_batch(&BatchContextRequest::Index {
                version: all["version"].as_str().map(str::to_owned),
                offset: 40
            })
            .is_err()
    );
    assert!(
        a.read_batch(&BatchContextRequest::Index {
            version: None,
            offset: 40
        })
        .is_err()
    );
}

#[test]
fn exact_materials_keep_order_partial_failure_and_recover() {
    let a = assembly(3, "精确🙂");
    let good = requests(&a);
    let mut input = good.clone();
    input[1].version = "stale".into();
    let result = a
        .read_batch(&BatchContextRequest::Materials {
            requests: input,
            start_index: 0,
        })
        .unwrap();
    assert_eq!(result["items"][0]["status"], "ok");
    assert_eq!(result["items"][1]["status"], "error");
    assert_eq!(result["items"][2]["status"], "ok");
    assert_eq!(result["items"][2]["requestIndex"], 2);
    assert_eq!(
        result["items"][2]["result"],
        a.read(&good[2].reference, Some(&good[2].version), 0)
            .unwrap()
    );
    assert!(result["nextRequestIndex"].is_null());
    let recovered = a
        .read_batch(&BatchContextRequest::Materials {
            requests: good,
            start_index: 0,
        })
        .unwrap();
    assert!(
        recovered["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["status"] == "ok")
    );
}

#[test]
fn large_unicode_materials_resume_without_skipping_requests() {
    let a = assembly(16, &"🙂".repeat(11_000));
    let requests = requests(&a);
    let mut start = 0;
    let mut seen = Vec::new();
    let mut batches = 0;
    loop {
        let result = a
            .read_batch(&BatchContextRequest::Materials {
                requests: requests.clone(),
                start_index: start,
            })
            .unwrap();
        assert!(result.to_string().len() <= BATCH_TEXT_BYTES);
        for item in result["items"].as_array().unwrap() {
            seen.push(item["requestIndex"].as_u64().unwrap());
            assert!(item["result"]["content"].as_str().unwrap().ends_with('🙂'));
        }
        batches += 1;
        match result["nextRequestIndex"].as_u64() {
            Some(next) => {
                assert!(next as usize > start);
                start = next as usize
            }
            None => break,
        }
    }
    assert_eq!(seen, (0..16).collect::<Vec<_>>());
    assert!(batches > 1 && batches < 16);
}

#[test]
fn index_byte_budget_and_item_limit_resume_with_exact_order() {
    let mut a = assembly(250, "small");
    for (entry, _) in a.materials.values_mut() {
        entry.sources[0].path = "p".repeat(1500);
    }
    let mut offset = 0;
    let mut version = None;
    let mut seen = Vec::new();
    loop {
        let page = a
            .read_batch(&BatchContextRequest::Index {
                version: version.clone(),
                offset,
            })
            .unwrap();
        assert!(page.to_string().len() <= BATCH_TEXT_BYTES);
        let items = page["items"].as_array().unwrap();
        assert!(items.len() < 200);
        seen.extend(
            items
                .iter()
                .map(|item| item["ref"].as_str().unwrap().to_string()),
        );
        version = page["version"].as_str().map(str::to_owned);
        match page["nextOffset"].as_u64() {
            Some(next) => {
                assert!(next as usize > offset);
                offset = next as usize
            }
            None => break,
        }
    }
    assert_eq!(seen.len(), 250);
    assert_eq!(seen.iter().collect::<BTreeSet<_>>().len(), 250);
    let small = assembly(250, "small");
    assert_eq!(
        small
            .read_batch(&BatchContextRequest::Index {
                version: None,
                offset: 0
            })
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        200
    );
    for (entry, _) in a.materials.values_mut() {
        entry.sources[0].path = "p".repeat(BATCH_TEXT_BYTES);
    }
    assert!(
        a.read_batch(&BatchContextRequest::Index {
            version: None,
            offset: 0
        })
        .is_err()
    );
}

#[test]
fn material_offsets_remain_distinct_from_batch_continuation() {
    let body = "🙂".repeat(13_000);
    let a = assembly(1, &body);
    let mut input = requests(&a);
    let first = a
        .read_batch(&BatchContextRequest::Materials {
            requests: input.clone(),
            start_index: 0,
        })
        .unwrap();
    assert!(first["nextRequestIndex"].is_null());
    input[0].offset = first["items"][0]["result"]["nextOffset"].as_u64().unwrap() as usize;
    let second = a
        .read_batch(&BatchContextRequest::Materials {
            requests: input.clone(),
            start_index: 0,
        })
        .unwrap();
    let joined = format!(
        "{}{}",
        first["items"][0]["result"]["content"].as_str().unwrap(),
        second["items"][0]["result"]["content"].as_str().unwrap()
    );
    assert_eq!(joined, format!("0:{body}"));
    assert!(second["items"][0]["result"]["nextOffset"].is_null());
    input[0].reference = "/outside/session/private-file".into();
    let denied = a
        .read_batch(&BatchContextRequest::Materials {
            requests: input,
            start_index: 0,
        })
        .unwrap();
    assert_eq!(denied["items"][0]["status"], "error");
}

#[test]
fn invalid_shape_and_limits_fail_without_mutation() {
    let a = assembly(1, "body");
    let before = a.index(0).unwrap();
    assert!(
        a.read_batch(&BatchContextRequest::Materials {
            requests: vec![],
            start_index: 0
        })
        .is_err()
    );
    assert!(
        a.read_batch(&BatchContextRequest::Materials {
            requests: vec![requests(&a)[0].clone(); 17],
            start_index: 0
        })
        .is_err()
    );
    assert!(
        a.read_batch(&BatchContextRequest::Materials {
            requests: requests(&a),
            start_index: 1
        })
        .is_err()
    );
    for value in [
        json!({"operation":"index","offset":null}),
        json!({"operation":"index","projectId":"other"}),
        json!({"operation":"materials","requests":[{"ref":"x","version":"v","offset":-1}]}),
    ] {
        assert!(serde_json::from_value::<BatchContextRequest>(value).is_err());
    }
    assert_eq!(a.index(0).unwrap(), before);
}
