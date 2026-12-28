use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use calorie_cup::ai::error::{AIError, FailureCategory};
use calorie_cup::ai::key_manager::{
    ApiKeyManager, KeyValidityStatus, RotationStrategy,
};
use calorie_cup::ai::key_storage::{KeySlot, KeyStorage, MemoryKeyStorage};
use calorie_cup::ai::{AIProvider, GroqProvider};
use calorie_cup::database::Database;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Clone)]
struct MockRule {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    delay_ms: u64,
}

impl MockRule {
    fn ok(text: &str) -> Self {
        let body = serde_json::json!({
            "choices": [{ "message": { "content": text } }],
            "usage": { "prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15 }
        })
        .to_string();
        Self {
            status: 200,
            headers: vec![],
            body,
            delay_ms: 0,
        }
    }

    fn err(status: u16, msg: &str) -> Self {
        let body = serde_json::json!({
            "error": { "message": msg, "code": format!("err_{}", status) }
        })
        .to_string();
        Self {
            status,
            headers: vec![],
            body,
            delay_ms: 0,
        }
    }
}

async fn spawn_mock_groq_server(
    rules: Arc<Mutex<HashMap<String, Vec<MockRule>>>>,
) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen_tokens = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen_clone = seen_tokens.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let rules_map = rules.clone();
            let seen = seen_clone.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let auth_token = req
                    .lines()
                    .find_map(|line| {
                        let lower = line.to_lowercase();
                        if lower.starts_with("authorization: bearer ") {
                            Some(line[22..].trim().to_string())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();

                seen.lock().unwrap().push(auth_token.clone());

                let rule = {
                    let mut map = rules_map.lock().unwrap();
                    if let Some(queue) = map.get_mut(&auth_token) {
                        if queue.len() > 1 {
                            queue.remove(0)
                        } else if !queue.is_empty() {
                            queue[0].clone()
                        } else {
                            MockRule::err(500, "no rule")
                        }
                    } else {
                        MockRule::err(401, "unknown key")
                    }
                };

                if rule.delay_ms > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(rule.delay_ms)).await;
                }

                let mut extra_headers = String::new();
                for (k, v) in &rule.headers {
                    extra_headers.push_str(&format!("{}: {}\r\n", k, v));
                }
                let resp = format!(
                    "HTTP/1.1 {} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n{}",
                    rule.status,
                    rule.body.len(),
                    extra_headers,
                    rule.body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    (format!("http://{}/v1/chat/completions", addr), seen_tokens)
}

fn setup_manager(db: Option<Database>) -> Arc<ApiKeyManager> {
    let storage: Arc<dyn KeyStorage> = Arc::new(MemoryKeyStorage::new());
    Arc::new(ApiKeyManager::new(storage, db).unwrap())
}

#[tokio::test]
async fn test_missing_api_key_configuration() {
    let km = setup_manager(None);
    let provider = GroqProvider::new(km);
    let err = provider.chat("What should I eat?").await.unwrap_err();
    assert_eq!(err, AIError::MissingCredentials);
}

#[tokio::test]
async fn test_only_one_key_and_primary_succeeds_with_three_keys() {
    let mut map = HashMap::new();
    map.insert("gsk_test_key_111111".to_string(), vec![MockRule::ok("Eat 2 boiled eggs.")]);
    map.insert("gsk_test_key_222222".to_string(), vec![MockRule::ok("From key 2")]);
    map.insert("gsk_test_key_333333".to_string(), vec![MockRule::ok("From key 3")]);
    let (url, seen) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    // 1. Only one key configured
    let km1 = setup_manager(None);
    km1.add_or_update_key(KeySlot::Key1, "gsk_test_key_111111").unwrap();
    let p1 = GroqProvider::with_endpoint(km1.clone(), url.clone());
    assert_eq!(p1.chat("Hi").await.unwrap(), "Eat 2 boiled eggs.");

    // 2. All three keys configured -> primary-first uses Key 1 only
    let db = Database::open_in_memory().unwrap();
    let km3 = setup_manager(Some(db.clone()));
    km3.add_or_update_key(KeySlot::Key1, "gsk_test_key_111111").unwrap();
    km3.add_or_update_key(KeySlot::Key2, "gsk_test_key_222222").unwrap();
    km3.add_or_update_key(KeySlot::Key3, "gsk_test_key_333333").unwrap();

    let p3 = GroqProvider::with_endpoint(km3.clone(), url);
    let reply = p3.chat("Dinner?").await.unwrap();
    assert_eq!(reply, "Eat 2 boiled eggs.");

    let cfg = km3.config_snapshot().unwrap();
    assert_eq!(cfg.active_slot, Some(KeySlot::Key1));
    assert_eq!(cfg.keys[0].validity, KeyValidityStatus::Valid);
    assert_eq!(cfg.keys[0].masked_preview, "gsk_••••1111");
    assert_eq!(seen.lock().unwrap().len(), 2);

    // Ensure plaintext keys are NEVER persisted in SQLite!
    let raw_db_json: String = db
        .conn()
        .unwrap()
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = 'groq_byok_config'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!raw_db_json.contains("gsk_test_key_111111"));
    assert!(!raw_db_json.contains("gsk_test_key_222222"));
}

#[tokio::test]
async fn test_429_rate_limit_rotates_and_recovers_after_cooldown() {
    let mut rate_limit = MockRule::err(429, "rate limit exceeded");
    rate_limit.headers.push(("Retry-After".into(), "1".into()));

    let mut map = HashMap::new();
    map.insert(
        "gsk_key_one_111111".to_string(),
        vec![rate_limit, MockRule::ok("Key 1 recovered!")],
    );
    map.insert(
        "gsk_key_two_222222".to_string(),
        vec![MockRule::ok("Served by Key 2")],
    );
    let (url, seen) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    let km = setup_manager(None);
    km.add_or_update_key(KeySlot::Key1, "gsk_key_one_111111").unwrap();
    km.add_or_update_key(KeySlot::Key2, "gsk_key_two_222222").unwrap();
    let provider = GroqProvider::with_endpoint(km.clone(), url);

    // First call: Key 1 gets 429 (Retry-After: 1), automatically fails over to Key 2
    let r1 = provider.chat("Protein tips").await.unwrap();
    assert_eq!(r1, "Served by Key 2");
    let cfg = km.config_snapshot().unwrap();
    assert_eq!(cfg.keys[0].validity, KeyValidityStatus::RateLimited);
    assert_eq!(cfg.keys[0].failure_category, FailureCategory::RateLimit);
    assert_eq!(cfg.active_slot, Some(KeySlot::Key2));

    // Wait > 1s for cooldown recovery
    tokio::time::sleep(std::time::Duration::from_millis(1150)).await;
    let r2 = provider.chat("Dinner?").await.unwrap();
    assert_eq!(r2, "Key 1 recovered!");
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &["gsk_key_one_111111", "gsk_key_two_222222", "gsk_key_one_111111"]
    );
}

#[tokio::test]
async fn test_401_invalid_key_rotates_and_skips_until_replaced() {
    let mut map = HashMap::new();
    map.insert("gsk_bad_key_111111".to_string(), vec![MockRule::err(401, "invalid api key")]);
    map.insert("gsk_good_key_22222".to_string(), vec![MockRule::ok("Secondary succeeded")]);
    map.insert("gsk_new_key_111111".to_string(), vec![MockRule::ok("Replaced primary succeeded")]);
    let (url, seen) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    let km = setup_manager(None);
    km.add_or_update_key(KeySlot::Key1, "gsk_bad_key_111111").unwrap();
    km.add_or_update_key(KeySlot::Key2, "gsk_good_key_22222").unwrap();
    let provider = GroqProvider::with_endpoint(km.clone(), url);

    // Call 1: Key 1 returns 401 -> marks Invalid -> rotates to Key 2
    assert_eq!(provider.chat("Hi").await.unwrap(), "Secondary succeeded");
    assert_eq!(km.config_snapshot().unwrap().keys[0].validity, KeyValidityStatus::Invalid);

    // Call 2: Key 1 must NOT be retried while Invalid
    assert_eq!(provider.chat("Hi again").await.unwrap(), "Secondary succeeded");
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &["gsk_bad_key_111111", "gsk_good_key_22222", "gsk_good_key_22222"]
    );

    // Replace Key 1 (or remove and add) -> becomes eligible again
    km.remove_key(KeySlot::Key1).unwrap();
    assert!(!km.config_snapshot().unwrap().keys[0].configured);
    km.add_or_update_key(KeySlot::Key1, "gsk_new_key_111111").unwrap();
    assert_eq!(provider.chat("Back on primary").await.unwrap(), "Replaced primary succeeded");
}

#[tokio::test]
async fn test_400_bad_request_does_not_rotate_keys() {
    let mut map = HashMap::new();
    map.insert("gsk_key_one_111111".to_string(), vec![MockRule::err(400, "invalid model param")]);
    map.insert("gsk_key_two_222222".to_string(), vec![MockRule::ok("Should not reach")]);
    let (url, seen) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    let km = setup_manager(None);
    km.add_or_update_key(KeySlot::Key1, "gsk_key_one_111111").unwrap();
    km.add_or_update_key(KeySlot::Key2, "gsk_key_two_222222").unwrap();
    let provider = GroqProvider::with_endpoint(km, url);

    let err = provider.chat("Bad request").await.unwrap_err();
    assert!(matches!(err, AIError::BadRequest { .. }));
    assert_eq!(seen.lock().unwrap().as_slice(), &["gsk_key_one_111111"]);
}

#[tokio::test]
async fn test_all_keys_fail_returns_structured_unavailable() {
    let mut map = HashMap::new();
    map.insert("gsk_key_one_111111".to_string(), vec![MockRule::err(503, "down")]);
    map.insert("gsk_key_two_222222".to_string(), vec![MockRule::err(403, "forbidden")]);
    map.insert("gsk_key_thr_333333".to_string(), vec![MockRule::err(500, "server error")]);
    let (url, _) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    let km = setup_manager(None);
    km.add_or_update_key(KeySlot::Key1, "gsk_key_one_111111").unwrap();
    km.add_or_update_key(KeySlot::Key2, "gsk_key_two_222222").unwrap();
    km.add_or_update_key(KeySlot::Key3, "gsk_key_thr_333333").unwrap();
    let provider = GroqProvider::with_endpoint(km, url);

    let err = provider.chat("Plan meal").await.unwrap_err();
    assert!(matches!(err, AIError::AllKeysUnavailable { .. }));
}

#[tokio::test]
async fn test_network_timeout_rotates_to_secondary_key() {
    let mut slow_rule = MockRule::ok("Too slow");
    slow_rule.delay_ms = 2200;

    let mut map = HashMap::new();
    map.insert("gsk_slow_key_11111".to_string(), vec![slow_rule]);
    map.insert("gsk_fast_key_22222".to_string(), vec![MockRule::ok("Fast backup")]);
    let (url, _) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    let km = setup_manager(None);
    km.update_preferences("llama-3.3-70b-versatile".into(), true, RotationStrategy::PrimaryFirst, 1)
        .unwrap();
    km.add_or_update_key(KeySlot::Key1, "gsk_slow_key_11111").unwrap();
    km.add_or_update_key(KeySlot::Key2, "gsk_fast_key_22222").unwrap();
    let provider = GroqProvider::with_endpoint(km.clone(), url);

    let res = provider.chat("Timeout failover").await.unwrap();
    assert_eq!(res, "Fast backup");
    assert_eq!(
        km.config_snapshot().unwrap().keys[0].failure_category,
        FailureCategory::Timeout
    );
}

#[tokio::test]
async fn test_round_robin_strategy_distributes_across_keys() {
    let mut map = HashMap::new();
    map.insert("gsk_rr_key_1111111".to_string(), vec![MockRule::ok("R1")]);
    map.insert("gsk_rr_key_2222222".to_string(), vec![MockRule::ok("R2")]);
    map.insert("gsk_rr_key_3333333".to_string(), vec![MockRule::ok("R3")]);
    let (url, seen) = spawn_mock_groq_server(Arc::new(Mutex::new(map))).await;

    let km = setup_manager(None);
    km.update_preferences("llama-3.3-70b-versatile".into(), true, RotationStrategy::RoundRobin, 10)
        .unwrap();
    km.add_or_update_key(KeySlot::Key1, "gsk_rr_key_1111111").unwrap();
    km.add_or_update_key(KeySlot::Key2, "gsk_rr_key_2222222").unwrap();
    km.add_or_update_key(KeySlot::Key3, "gsk_rr_key_3333333").unwrap();

    let provider = GroqProvider::with_endpoint(km, url);
    assert_eq!(provider.chat("1").await.unwrap(), "R1");
    assert_eq!(provider.chat("2").await.unwrap(), "R2");
    assert_eq!(provider.chat("3").await.unwrap(), "R3");

    assert_eq!(
        seen.lock().unwrap().as_slice(),
        &["gsk_rr_key_1111111", "gsk_rr_key_2222222", "gsk_rr_key_3333333"]
    );
}
