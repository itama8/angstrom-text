//! Single-process LAN workspace. Each conditional save atomically replaces one
//! record (document plus private revision metadata) under the same lock.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use angstrom_engine::{Document, Template};
use serde_json::{json, Map, Value};

pub struct Workspace {
    root: PathBuf,
    id: String,
    records: Mutex<()>,
}

type Reply = (u16, Value);
const MAX_REVISIONS: usize = 50;
const HISTORY_BYTES: usize = 512 * 1024;
const META: &str = "_angstrom";

fn error(status: u16, message: &str) -> Reply {
    (status, json!({"error": message}))
}

fn read(path: &Path) -> Result<Option<Value>, Reply> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
            .ok()
            .filter(Value::is_object)
            .map(Some)
            .ok_or_else(|| error(500, "Could not read the saved file")),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(error(500, "Could not open the saved file")),
    }
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = path.with_extension(format!("{}.{nonce:x}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

// Old values for changed fields; blocks and marks keep only the replaced slice.
fn reverse_diff(before: &Map<String, Value>, after: &Map<String, Value>) -> Value {
    let mut patch = Map::new();
    for (key, prior) in before {
        match after.get(key) {
            Some(next) if prior == next => {}
            Some(next)
                if (key == "blocks" || key == "marks") && prior.is_array() && next.is_array() =>
            {
                let a = prior.as_array().unwrap();
                let b = next.as_array().unwrap();
                let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
                let suffix = a[prefix..]
                    .iter()
                    .rev()
                    .zip(b[prefix..].iter().rev())
                    .take_while(|(x, y)| x == y)
                    .count();
                patch.insert(key.clone(), json!({"start":prefix,"remove":b.len()-prefix-suffix,"insert":a[prefix..a.len()-suffix]}));
            }
            _ => {
                patch.insert(key.clone(), json!({"value":prior}));
            }
        }
    }
    for key in after.keys().filter(|key| !before.contains_key(*key)) {
        patch.insert(key.clone(), json!({"absent":true}));
    }
    Value::Object(patch)
}

fn data_only(mut record: Value) -> Value {
    if let Some(data) = record.as_object_mut() {
        data.remove(META);
    }
    record
}

fn public(record: Value) -> Value {
    let metadata = record[META].clone();
    json!({"revision":metadata["revision"],"title":metadata["title"],"data":data_only(record)})
}

fn valid_doc(data: &Value) -> bool {
    Document::from_json(&data.to_string())
        .ok()
        .is_some_and(|doc| {
            Template::parse(&doc.template)
                .ok()
                .is_some_and(|template| doc.validate(&template).is_ok())
        })
}

fn valid_catalog(data: &Value) -> bool {
    let valid_source = |source: &Value| {
        source
            .as_str()
            .is_some_and(|text| Template::parse(text).is_ok())
    };
    data["saved"].as_array().is_some_and(|saved| {
        saved.iter().all(|entry| {
            entry["name"]
                .as_str()
                .is_some_and(|name| !name.trim().is_empty() && name.chars().count() <= 120)
                && valid_source(&entry["source"])
        })
    }) && data["overrides"].as_object().is_some_and(|overrides| {
        overrides.iter().all(|(id, source)| {
            matches!(
                id.as_str(),
                "default"
                    | "proposal"
                    | "engineering-report"
                    | "essay"
                    | "notes"
                    | "apa-paper"
                    | "mla-paper"
                    | "ieee-paper"
                    | "exam-paper"
                    | "assignment"
                    | "formal-letter"
                    | "din-5008-letter"
                    | "memo"
                    | "software-doc"
                    | "resume"
                    | "meeting-minutes"
                    | "invoice"
                    | "press-release"
                    | "sop"
                    | "lab-report"
                    | "thesis-chapter"
                    | "policy-brief"
                    | "grant-application"
                    | "recipe"
                    | "planner"
                    | "newsletter"
            ) && valid_source(source)
        })
    })
}

impl Workspace {
    pub fn open(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(root.join("documents"))?;
        let identity = root.join("workspace-id");
        let id = match fs::read_to_string(&identity) {
            Ok(id) if valid_id(&id) => id,
            Ok(_) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Invalid workspace ID",
                ))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos();
                let id = format!("{stamp:x}-{:x}", std::process::id());
                atomic_write(&identity, id.as_bytes())?;
                id
            }
            Err(err) => return Err(err),
        };
        Ok(Self {
            root,
            id,
            records: Mutex::new(()),
        })
    }

    /// Seed a new guided workspace, never replacing an existing document.
    pub fn seed_sample(&self, proposal: &str) -> Result<(), String> {
        let folders = fs::read_dir(self.root.join("documents")).map_err(|err| err.to_string())?;
        for entry in folders {
            if entry
                .map_err(|err| err.to_string())?
                .path()
                .extension()
                .is_some_and(|ext| ext == "angst")
            {
                return Ok(());
            }
        }
        let mut sample: Value = serde_json::from_str(include_str!("../../../web/starter.json"))
            .map_err(|err| err.to_string())?;
        sample["template"] = Value::String(proposal.to_owned());
        sample["templateId"] = json!("proposal");
        let payload = json!({"workspace": self.id,"revision": 0,"title": "Rainwater Harvesting Retrofit","data":sample});
        let (status, response) = self.handle(
            "PUT",
            "/api/workspace/doc/starter",
            payload.to_string().as_bytes(),
        );
        if status == 200 {
            Ok(())
        } else {
            Err(format!("Could not open the starter report: {response}"))
        }
    }

    pub fn handle(&self, method: &str, path: &str, body: &[u8]) -> Reply {
        self.try_handle(method, path, body)
            .unwrap_or_else(|reply| reply)
    }

    fn try_handle(&self, method: &str, path: &str, body: &[u8]) -> Result<Reply, Reply> {
        let _guard = self
            .records
            .lock()
            .map_err(|_| error(500, "Workspace unavailable"))?;
        if path == "/api/workspace" && method == "GET" {
            let mut docs = Vec::new();
            for entry in fs::read_dir(self.root.join("documents"))
                .map_err(|_| error(500, "Could not list documents"))?
            {
                let path = entry
                    .map_err(|_| error(500, "Could not list documents"))?
                    .path();
                if let Some(id) = path
                    .file_stem()
                    .and_then(|id| id.to_str())
                    .filter(|id| valid_id(id))
                {
                    if path.extension().is_some_and(|x| x == "angst") {
                        if let Some(record) = read(&path)? {
                            docs.push(json!({"id":id, "title":record[META]["title"].as_str().unwrap_or(id)}));
                        }
                    }
                }
            }
            docs.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
            return Ok((200, json!({"workspace":self.id,"documents":docs})));
        }
        let catalog = path == "/api/workspace/templates";
        let file = if catalog {
            self.root.join("templates.json")
        } else {
            let id = path
                .strip_prefix("/api/workspace/doc/")
                .filter(|id| valid_id(id))
                .ok_or_else(|| error(404, "Document not found"))?;
            self.root.join("documents").join(format!("{id}.angst"))
        };
        let current = read(&file)?;
        if method == "GET" {
            return Ok(current
                .map(|record| (200, public(record)))
                .unwrap_or_else(|| error(404, "Not found")));
        }
        if method != "PUT" {
            return Err(error(405, "Method not allowed"));
        }
        let change: Value = serde_json::from_slice(body).map_err(|_| error(400, "Invalid save"))?;
        if change["workspace"].as_str() != Some(self.id.as_str()) {
            return Err(error(409, "A different workspace is open"));
        }
        let revision = current
            .as_ref()
            .and_then(|record| record[META]["revision"].as_u64())
            .unwrap_or(0);
        let title = change["title"]
            .as_str()
            .filter(|title| !title.trim().is_empty() && title.chars().count() <= 120);
        if !(if catalog {
            valid_catalog(&change["data"])
        } else {
            title.is_some() && valid_doc(&change["data"])
        }) {
            return Err(error(400, "Invalid document or template library"));
        }
        let mut next = data_only(change["data"].clone());
        if change["revision"].as_u64() != Some(revision) {
            let resent = current.as_ref().is_some_and(|record| {
                record[META]["title"].as_str() == title && data_only(record.clone()) == next
            });
            if resent {
                return Ok((200, json!({"revision":revision})));
            }
            return Err(error(409, "A newer version already exists"));
        }
        let mut history = Vec::new();
        if let Some(current) = current {
            let metadata = current[META].clone();
            let current = data_only(current);
            if current == next && metadata["title"].as_str() == title {
                return Ok((200, json!({"revision":revision})));
            }
            history = metadata["history"].as_array().cloned().unwrap_or_default();
            let patch = reverse_diff(current.as_object().unwrap(), next.as_object().unwrap());
            let at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            history.push(
                json!({"toRevision":revision,"at":at,"title":metadata["title"],"before":patch}),
            );
            let mut bytes = 0;
            let keep = history
                .iter()
                .rev()
                .take(MAX_REVISIONS)
                .take_while(|patch| {
                    bytes += patch.to_string().len();
                    bytes <= HISTORY_BYTES
                })
                .count();
            history.drain(..history.len() - keep);
        }
        let revision = revision + 1;
        next[META] = json!({"revision":revision,"title":title,"history":history});
        atomic_write(&file, next.to_string().as_bytes())
            .map_err(|_| error(500, "Could not write the saved file"))?;
        Ok((200, json!({"revision":revision})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    fn fixture() -> (Workspace, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "angstrom-storage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        (Workspace::open(root.clone()).unwrap(), root)
    }

    const DOC: &str = "/api/workspace/doc/design";

    fn data(text: &str) -> Value {
        json!({"version": 2, "template":"Body {}", "blocks": [
            {"type":"paragraph","id":"p1","role":"Body","text":"unchanged"},
            {"type":"paragraph","id":"p2","role":"Body","text":text},
            {"type":"paragraph","id":"p3","role":"Body","text":"unchanged too"}
        ], "marks": []})
    }

    fn save(workspace: &Workspace, revision: u64, text: &str) -> Reply {
        workspace.handle("PUT", DOC, json!({"workspace":workspace.id,"revision":revision,"title":"Intake design","data":data(text)}).to_string().as_bytes())
    }

    #[test]
    fn document_revisions_guard_two_writers_and_keep_reverse_delta_across_restart() {
        let (workspace, root) = fixture();
        assert_eq!(save(&workspace, 0, "initial"), (200, json!({"revision":1})));
        let workspace = Arc::new(workspace);
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = ["laptop", "phone"]
            .into_iter()
            .map(|text| {
                let workspace = workspace.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    (text, save(&workspace, 1, text).0)
                })
            })
            .collect();
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        let winner = results.iter().find(|result| result.1 == 200).unwrap().0;
        assert_eq!(results.iter().filter(|result| result.1 == 409).count(), 1);
        drop(workspace);
        let reopened = Workspace::open(root.clone()).unwrap();
        let (_, doc) = reopened.handle("GET", DOC, &[]);
        assert_eq!(doc["revision"], 2);
        assert_eq!(doc["data"], data(winner));
        assert!(
            doc["data"].get(META).is_none(),
            "public response must not contain history"
        );
        let file = read(&root.join("documents/design.angst")).unwrap().unwrap();
        assert!(valid_doc(&file));
        let delta = &file[META]["history"][0]["before"]["blocks"];
        assert_eq!(delta["start"], 1);
        assert_eq!(delta["remove"], 1);
        assert_eq!(delta["insert"][0]["text"], "initial");
        assert_eq!(
            reopened.handle("GET", "/api/workspace", &[]).1["documents"][0]["title"],
            "Intake design"
        );
        assert_eq!(
            reopened
                .handle("PUT", "/api/workspace/doc/../outside", b"{}")
                .0,
            404
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn template_library_revisions_do_not_change_documents() {
        let (workspace, root) = fixture();
        assert_eq!(
            save(&workspace, 0, "document"),
            (200, json!({"revision":1}))
        );
        let catalog = "/api/workspace/templates";
        let set = |revision, overrides: Value| {
            workspace.handle("PUT", catalog,
            json!({"workspace":workspace.id,"revision":revision,"data":{"saved":[],"overrides":overrides}}).to_string().as_bytes())
        };
        assert_eq!(
            set(0, json!({"default":"Body { font-size: 19pt; }"})).0,
            200
        );
        assert_eq!(set(0, json!({})).0, 409);
        assert_eq!(set(1, json!({"default":"invalid rule"})).0, 400);
        assert_eq!(set(1, json!({})).0, 200);
        assert_eq!(
            workspace.handle("GET", catalog, &[]).1["data"]["overrides"],
            json!({})
        );
        assert_eq!(
            workspace.handle("GET", DOC, &[]).1["data"]["template"],
            "Body {}"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
