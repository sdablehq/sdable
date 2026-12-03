#![cfg(test)]
use super::*;

#[test]
fn mixed_original_images_and_text_keep_identity_and_item_failures() {
    let directory = tempfile::tempdir().unwrap();
    let mut image: sdable_core::evidence::EvidenceRecord = serde_json::from_value(json!({
        "id":"image:one","projectId":"p","changeId":"c","attemptId":"a","kind":"image","summary":null,"contentHash":"hash","content":"data:image/png;base64,AQID"
    })).unwrap();
    image.content =
        sdable_core::evidence::resources::retain(directory.path(), &image.content).unwrap();
    let mut broken = image.clone();
    broken.id = "image:missing".to_string().into();
    broken.content = "not-an-image".into();
    let material = |key: &str, offset| json!({"offset":offset,"content":"metadata","material":{"sources":[{"kind":"evidence","key":key}]}});
    let original = json!({"nextRequestIndex":null,"items":[
        {"requestIndex":0,"ref":"r0","status":"ok","result":material("image:one",0)},
        {"requestIndex":1,"ref":"r1","status":"ok","result":{"offset":0,"content":"text","material":{"sources":[]}}},
        {"requestIndex":2,"ref":"r2","status":"ok","result":material("image:missing",0)},
        {"requestIndex":3,"ref":"r3","status":"ok","result":material("image:one",1)}
    ]});
    let reported = std::cell::RefCell::new(Vec::new());
    let outcome = attach_images(original, &[image, broken], &[], directory.path(), |error| {
        reported.borrow_mut().push(error)
    })
    .unwrap();
    assert!(outcome.is_error);
    assert_eq!(reported.borrow().len(), 1);
    let result = outcome.data.as_ref().unwrap();
    assert_eq!(result["items"][0]["result"]["imageEvidenceId"], "image:one");
    assert_eq!(result["items"][1]["result"]["content"], "text");
    assert_eq!(result["items"][2]["status"], "error");
    assert!(result["items"][2].get("result").is_none());
    let images: Vec<_> = outcome
        .content
        .as_ref()
        .unwrap()
        .iter()
        .filter(|v| v["type"] == "image")
        .collect();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0]["data"], "AQID");
    assert!(
        outcome.content.as_ref().unwrap()[0]["text"]
            .as_str()
            .unwrap()
            .contains("requestIndex=0")
    );
    assert!(!result["items"].to_string().contains("AQID"));
    let tool = batch_context_tool(move |_| Ok(outcome.clone()));
    let response = (tool.handler)(json!({"operation":"index"})).unwrap();
    assert!(response.is_error);
}
