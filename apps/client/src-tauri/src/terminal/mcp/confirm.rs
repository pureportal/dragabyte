use super::{tools::ToolError, Peer};
use serde_json::{json, Value};
use std::{
    collections::{hash_map::RandomState, HashMap},
    hash::{BuildHasher, Hasher},
    time::{Duration, Instant},
};

const CONFIRMATION_LIFETIME: Duration = Duration::from_secs(600);
const CANNOT_ASK: &str =
    "This needs your confirmation, which this client cannot ask for. Delete it in Dragabyte instead.";
const DECLINED: &str = "You did not confirm, so nothing changed.";

fn requested_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "confirm": { "type": "boolean", "title": "Confirm", "description": "Move it to the recycle bin now" },
        },
        "required": ["confirm"],
    })
}

fn accepted(answer: &Value) -> bool {
    answer["action"] == "accept" && answer["content"]["confirm"] == true
}

pub(super) fn legacy(
    peer: &mut dyn Peer,
    message: &str,
    can_ask: bool,
) -> Result<Option<Value>, ToolError> {
    if !can_ask {
        return Err(ToolError::forbidden(CANNOT_ASK));
    }
    let answer = peer
        .ask(
            "elicitation/create",
            json!({ "message": message, "requestedSchema": requested_schema() }),
        )
        .map_err(ToolError::unavailable)?;
    if accepted(&answer) {
        Ok(None)
    } else {
        Err(ToolError::forbidden(DECLINED))
    }
}

struct Pending {
    binding: String,
    issued: Instant,
}

#[derive(Default)]
pub(super) struct Confirmations {
    pending: HashMap<String, Pending>,
    random: RandomState,
    issued: u64,
}

impl Confirmations {
    pub(super) fn modern(
        &mut self,
        tool: &str,
        arguments: &Value,
        params: &Value,
        message: &str,
        can_ask: bool,
    ) -> Result<Option<Value>, ToolError> {
        if !can_ask {
            return Err(ToolError::forbidden(CANNOT_ASK));
        }
        self.pending
            .retain(|_, pending| pending.issued.elapsed() < CONFIRMATION_LIFETIME);
        let binding = format!("{tool}\n{arguments}");
        if let Some(state) = params["requestState"].as_str() {
            if self
                .pending
                .get(state)
                .is_some_and(|pending| pending.binding == binding)
            {
                let answer = &params["inputResponses"]["confirm"];
                if !answer.is_null() {
                    self.pending.remove(state);
                    return if accepted(answer) {
                        Ok(None)
                    } else {
                        Err(ToolError::forbidden(DECLINED))
                    };
                }
            }
        }
        let state = self.token();
        self.pending.insert(
            state.clone(),
            Pending {
                binding,
                issued: Instant::now(),
            },
        );
        Ok(Some(json!({
            "resultType": "input_required",
            "inputRequests": {
                "confirm": {
                    "method": "elicitation/create",
                    "params": { "mode": "form", "message": message, "requestedSchema": requested_schema() },
                },
            },
            "requestState": state,
        })))
    }

    fn token(&mut self) -> String {
        self.issued += 1;
        let mut token = String::new();
        for part in 0..2u64 {
            let mut hasher = self.random.build_hasher();
            hasher.write_u64(self.issued);
            hasher.write_u64(part);
            hasher.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_nanos()),
            );
            token.push_str(&format!("{:016x}", hasher.finish()));
        }
        token
    }
}
