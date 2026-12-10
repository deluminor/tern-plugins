use super::wire;
use crate::engine::{agent, VaultHost};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Sender};
use std::thread;

const RECEIPTS: usize = 200;

pub struct AgentCall {
    pub id: String,
    pub method: String,
    pub params: Value,
}

pub fn start(host: VaultHost, out: Sender<Value>) -> Sender<AgentCall> {
    let (tx, rx) = mpsc::channel::<AgentCall>();
    thread::spawn(move || {
        let mut receipts = Receipts::default();
        for call in rx {
            let result = receipts.run(&call, || agent::dispatch(&host, &call.method, &call.params));
            if out.send(wire::agent_reply(&call.id, result)).is_err() {
                return;
            }
        }
    });
    tx
}

#[derive(Default)]
struct Receipts {
    order: VecDeque<String>,
    results: HashMap<String, (String, Value)>,
}

impl Receipts {
    fn run(
        &mut self,
        call: &AgentCall,
        work: impl FnOnce() -> Result<Value, String>,
    ) -> Result<Value, String> {
        let Some(key) = receipt_key(call) else {
            return work();
        };
        let fingerprint = fingerprint(&call.params);
        if let Some((stored_for, stored)) = self.results.get(&key) {
            if *stored_for != fingerprint {
                return Err("This requestId was already used for a different request.".into());
            }
            return Ok(stored.clone());
        }

        let result = work()?;
        if self.order.len() == RECEIPTS {
            if let Some(oldest) = self.order.pop_front() {
                self.results.remove(&oldest);
            }
        }
        self.order.push_back(key.clone());
        self.results.insert(key, (fingerprint, result.clone()));
        Ok(result)
    }
}

fn fingerprint(params: &Value) -> String {
    let mut params = params.clone();
    if let Value::Object(map) = &mut params {
        map.remove("resumed");
    }
    format!("{:x}", Sha256::digest(params.to_string()))
}

fn receipt_key(call: &AgentCall) -> Option<String> {
    if !matches!(
        call.method.as_str(),
        "knowledge.write" | "knowledge.toggle_task"
    ) {
        return None;
    }
    let id = call.params.get("requestId")?.as_str()?;
    (!id.trim().is_empty()).then(|| format!("{}\n{id}", call.method))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    impl AgentCall {
        fn clone_call(&self) -> AgentCall {
            AgentCall {
                id: self.id.clone(),
                method: self.method.clone(),
                params: self.params.clone(),
            }
        }
    }

    fn write(request: usize) -> AgentCall {
        AgentCall {
            id: "a".into(),
            method: "knowledge.write".into(),
            params: json!({ "requestId": format!("r{request}") }),
        }
    }

    #[test]
    fn the_oldest_receipt_is_forgotten_past_the_bound() {
        let mut receipts = Receipts::default();
        for request in 0..=RECEIPTS {
            receipts
                .run(&write(request), || Ok(json!(request)))
                .unwrap();
        }
        assert_eq!(
            receipts.run(&write(RECEIPTS), || Ok(json!("again"))),
            Ok(json!(RECEIPTS))
        );
        assert_eq!(
            receipts.run(&write(0), || Ok(json!("again"))),
            Ok(json!("again"))
        );
    }

    #[test]
    fn failures_are_not_remembered() {
        let mut receipts = Receipts::default();
        assert!(receipts.run(&write(1), || Err("busy".into())).is_err());
        assert_eq!(receipts.run(&write(1), || Ok(json!(1))), Ok(json!(1)));
    }

    #[test]
    fn a_reused_request_id_with_other_params_is_refused() {
        let mut receipts = Receipts::default();
        let first = AgentCall {
            id: "a".into(),
            method: "knowledge.write".into(),
            params: json!({ "requestId": "r", "path": "a.md", "body": "one" }),
        };
        let other = AgentCall {
            params: json!({ "requestId": "r", "path": "b.md", "body": "two" }),
            ..first.clone_call()
        };
        let resumed = AgentCall {
            params: json!({ "requestId": "r", "path": "a.md", "body": "one", "resumed": true }),
            ..first.clone_call()
        };
        assert_eq!(
            receipts.run(&first, || Ok(json!("done"))),
            Ok(json!("done"))
        );
        assert!(receipts.run(&other, || Ok(json!("wrote"))).is_err());
        assert_eq!(
            receipts.run(&resumed, || Ok(json!("again"))),
            Ok(json!("done"))
        );
    }
}
