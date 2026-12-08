use super::*;
use serde::Deserialize;

pub const BATCH_TEXT_BYTES: usize = 128 * 1024;
const BATCH_INDEX_ITEMS: usize = 200;
const BATCH_MATERIALS: usize = 16;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialReadRequest {
    #[serde(rename = "ref")]
    pub reference: String,
    pub version: String,
    #[serde(default)]
    pub offset: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "operation", rename_all = "camelCase", deny_unknown_fields)]
pub enum BatchContextRequest {
    Guides {
        ids: Vec<String>,
    },
    Index {
        version: Option<String>,
        #[serde(default)]
        offset: usize,
    },
    Materials {
        requests: Vec<MaterialReadRequest>,
        #[serde(default, rename = "startIndex")]
        start_index: usize,
    },
}

impl AgentContextAssembly {
    pub fn read_batch(&self, request: &BatchContextRequest) -> Result<Value, String> {
        match request {
            BatchContextRequest::Guides { ids } => {
                if ids.is_empty()
                    || ids.len() > BATCH_MATERIALS
                    || ids.iter().any(|id| id.is_empty() || id.len() > 256)
                {
                    return Err(
                        "Guide reads require 1 to 16 non-empty IDs of at most 256 bytes".into(),
                    );
                }
                let mut result = self.with_workspace_material_change(json!({"items":[]}));
                for (index, id) in ids.iter().enumerate() {
                    let mut item = match self.guides.get(id) {
                        Some(record) => {
                            json!({"requestIndex":index,"id":id,"status":"ok","result":record})
                        }
                        None => {
                            json!({"requestIndex":index,"id":id,"status":"error","error":"Current accepted Guide is unavailable in this Project"})
                        }
                    };
                    if result.to_string().len() + item.to_string().len() > BATCH_TEXT_BYTES - 1024 {
                        item = json!({"requestIndex":index,"id":id,"status":"error","error":"Guide exceeds remaining batch budget; read this ID separately or use the versioned material reader"});
                    }
                    result["items"].as_array_mut().expect("items").push(item);
                }
                Ok(result)
            }
            BatchContextRequest::Index { version, offset } => {
                let mut result = self.read_index(version.as_deref(), *offset, BATCH_INDEX_ITEMS)?;
                let entries = result["items"].as_array().expect("index items");
                let mut bytes = 256;
                let mut retained = 0;
                for entry in entries {
                    let size = entry.to_string().len() + 1;
                    if bytes + size > BATCH_TEXT_BYTES {
                        break;
                    }
                    bytes += size;
                    retained += 1;
                }
                if retained == 0 && !entries.is_empty() {
                    return Err(
                        "Context index entry exceeds batch text budget; use sdable_read_context"
                            .into(),
                    );
                }
                result["items"]
                    .as_array_mut()
                    .expect("index items")
                    .truncate(retained);
                let end = offset + retained;
                result["nextOffset"] = if end < self.materials.len() {
                    json!(end)
                } else {
                    Value::Null
                };
                result["omitted"] = json!(self.materials.len() - end);
                Ok(result)
            }
            BatchContextRequest::Materials {
                requests,
                start_index,
            } => Self::read_material_batch_with(
                Some(self),
                requests,
                *start_index,
                |request| self.read(&request.reference, Some(&request.version), request.offset),
                |error| (error, None),
            ),
        }
    }

    pub fn read_material_batch_with<E>(
        context: Option<&Self>,
        requests: &[MaterialReadRequest],
        start_index: usize,
        mut read: impl FnMut(&MaterialReadRequest) -> Result<Value, E>,
        mut describe_error: impl FnMut(E) -> (String, Option<Value>),
    ) -> Result<Value, String> {
        if requests.is_empty() || requests.len() > BATCH_MATERIALS {
            return Err("Batch context requires 1 to 16 material requests".into());
        }
        if start_index >= requests.len() {
            return Err("Batch startIndex is out of range".into());
        }
        if requests.iter().any(|r| {
            r.reference.is_empty()
                || r.reference.len() > 256
                || r.version.is_empty()
                || r.version.len() > 128
        }) {
            return Err("Batch material ref/version is empty or too long".into());
        }
        let mut result = json!({"items":[], "nextRequestIndex":null});
        if let Some(context) = context {
            result = context.with_workspace_material_change(result);
        }
        for (index, request) in requests.iter().enumerate().skip(start_index) {
            let item = if request.reference == "index" {
                json!({"requestIndex":index, "ref":request.reference, "status":"error", "error":"Use operation=index for the catalog"})
            } else {
                match read(request) {
                    Ok(value) => {
                        json!({"requestIndex":index, "ref":request.reference, "status":"ok", "result":value})
                    }
                    Err(error) => {
                        let (message, diagnostic) = describe_error(error);
                        let mut item = json!({"requestIndex":index, "ref":request.reference, "status":"error", "error":message});
                        if let Some(diagnostic) = diagnostic {
                            item["diagnostic"] = diagnostic;
                        }
                        item
                    }
                }
            };
            result["items"]
                .as_array_mut()
                .expect("batch items")
                .push(item);
            result["nextRequestIndex"] = if index + 1 < requests.len() {
                json!(index + 1)
            } else {
                Value::Null
            };
            if result.to_string().len() > BATCH_TEXT_BYTES {
                let items = result["items"].as_array_mut().expect("batch items");
                items.pop();
                if items.is_empty() {
                    return Err(
                        "Context material exceeds batch text budget; use sdable_read_context"
                            .into(),
                    );
                }
                result["nextRequestIndex"] = json!(index);
                break;
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
