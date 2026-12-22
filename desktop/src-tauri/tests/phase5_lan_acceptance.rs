use ai_chara_play_lib::db::DatabaseManager;
use ai_chara_play_lib::events_hub::SharedEventHub;
use ai_chara_play_lib::lan_server::{build_lan_router_for_tests, LanServerManager};
use ai_chara_play_lib::llama_orchestrator::DualAIOrchestrator;
use ai_chara_play_lib::portable::PortablePaths;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;

static P5_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempWorkspace {
    root: PathBuf,
    paths: PortablePaths,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = P5_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ai_chara_play_p5_accept_{label}_{}_{}_{}",
            std::process::id(),
            nanos,
            seq
        ));
        let paths = PortablePaths::from_root(root.clone());
        Self { root, paths }
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[tokio::test]
async fn acceptance_lan_server_pairing_auth_chat_sse_and_disconnect() {
    let ws = TempWorkspace::new("lan_e2e");
    ws.paths.ensure_directories().expect("ensure dirs");
    let (db_raw, _) = DatabaseManager::open_and_migrate(&ws.paths).expect("open db");
    let db = Arc::new(db_raw);
    let orch = Arc::new(DualAIOrchestrator::new(
        ws.paths.runtime_dir.clone(),
        Arc::clone(&db),
    ));
    let events = Arc::new(SharedEventHub::new());
    let lan = LanServerManager::new(Arc::clone(&db), Arc::clone(&orch), Arc::clone(&events));

    // Verifica modalità Porta Automatica / Manuale senza lasciare porte occupate
    let initial_status = lan.status();
    assert!(!initial_status.enabled);
    assert!(!initial_status.running);
    assert_eq!(initial_status.port_mode, "auto");

    let manual_cfg = lan
        .set_port_config("manual", Some(18785))
        .await
        .expect("set manual port");
    assert_eq!(manual_cfg.port_mode, "manual");
    assert_eq!(manual_cfg.manual_port, 18785);
    assert!(manual_cfg.qr_payload.contains("port=18785"));

    let auto_cfg = lan
        .set_port_config("auto", None)
        .await
        .expect("set auto port");
    assert_eq!(auto_cfg.port_mode, "auto");

    // 1. Quando LAN è spento, ping restituisce 403 LAN_DISABLED sul router di test
    let router = build_lan_router_for_tests(
        Arc::clone(&db),
        Arc::clone(&orch),
        Arc::clone(&events),
        Arc::clone(&lan),
    );
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let server_task = tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });

    let base = format!("http://127.0.0.1:{port}");
    // La verifica della chiave del PC è provata a parte in lan_tls; qui contano i percorsi.
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();

    let ping_disabled = client.get(format!("{base}/api/v2/lan/ping")).send().await.unwrap();
    assert_eq!(ping_disabled.status(), reqwest::StatusCode::FORBIDDEN);
    let err_body: Value = ping_disabled.json().await.unwrap();
    assert_eq!(err_body["error"], "LAN_DISABLED");

    // 2. Abilitiamo davvero il server LAN (porta automatica libera) e usiamo la porta reale
    let enabled_status = lan.set_enabled(true).await.expect("enable real lan");
    assert!(enabled_status.enabled);
    assert!(enabled_status.running);
    assert!(enabled_status.active_port > 0);
    let live_base = format!("https://127.0.0.1:{}", enabled_status.active_port);

    // GET / -> niente UI HTML, solo Android
    let root_resp = client.get(format!("{live_base}/")).send().await.unwrap();
    assert_eq!(root_resp.status(), reqwest::StatusCode::NOT_FOUND);
    let root_json: Value = root_resp.json().await.unwrap();
    assert_eq!(root_json["error"], "ANDROID_COMPANION_ONLY");

    let ping_ok = client
        .get(format!("{live_base}/api/v2/lan/ping"))
        .send()
        .await
        .unwrap();
    assert_eq!(ping_ok.status(), reqwest::StatusCode::OK);
    let ping_json: Value = ping_ok.json().await.unwrap();
    assert_eq!(ping_json["protocol"], "aicp-lan-v3");
    assert_eq!(ping_json["min_android_sdk"], 35);
    assert_eq!(ping_json["android_only"], true);

    // 3. Bootstrap senza Bearer deve fallire con 401 anche su loopback
    let unauth = client
        .get(format!("{live_base}/api/v2/lan/bootstrap"))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 4. Android SDK < 35 rifiutato anche con PIN corretto
    let pin = enabled_status.pin_display.replace('-', "");
    assert_eq!(pin.len(), 6);
    assert!(!enabled_status.qr_svg.contains(&pin));

    let old_android = client
        .post(format!("{live_base}/api/v2/lan/pair"))
        .json(&json!({
            "pin": pin,
            "device_name": "Old Android 14",
            "android_sdk": 34
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(old_android.status(), reqwest::StatusCode::BAD_REQUEST);
    let old_json: Value = old_android.json().await.unwrap();
    assert_eq!(old_json["error"], "UNSUPPORTED_ANDROID_VERSION");

    // 5. Pairing valido Android 15+ (API 36)
    let pair_resp = client
        .post(format!("{live_base}/api/v2/lan/pair"))
        .json(&json!({
            "pin": pin,
            "device_name": "Pixel Emulator API 36",
            "android_sdk": 36
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(pair_resp.status(), reqwest::StatusCode::OK);
    let pair_json: Value = pair_resp.json().await.unwrap();
    let token = pair_json["session_token"].as_str().unwrap().to_string();
    let device_id = pair_json["device_id"].as_str().unwrap().to_string();
    assert!(!token.is_empty());

    // 6. Bootstrap autenticato
    let boot_resp = client
        .get(format!("{live_base}/api/v2/lan/bootstrap"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(boot_resp.status(), reqwest::StatusCode::OK);
    let boot_json: Value = boot_resp.json().await.unwrap();
    assert!(boot_json["stories"].as_array().unwrap().len() >= 1);
    assert!(boot_json["characters"].as_array().unwrap().len() >= 1);

    // 7. Apri stream SSE /api/v2/lan/events e poi crea storia + prima mossa AI simulata
    let sse_resp = client
        .get(format!("{live_base}/api/v2/lan/events"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), reqwest::StatusCode::OK);
    let mut sse_stream = sse_resp.bytes_stream();

    let created = client
        .post(format!("{live_base}/api/v2/lan/stories"))
        .bearer_auth(&token)
        .json(&json!({
            "title": "Notte a Venezia da Smartphone",
            "active_character_ids": ["char_elena"]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), reqwest::StatusCode::OK);
    let story_json: Value = created.json().await.unwrap();
    let story_id = story_json["id"].as_str().unwrap().to_string();
    assert!(story_json["messages"].as_array().unwrap().is_empty());

    let ai_start = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/start"))
        .bearer_auth(&token)
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(ai_start.status(), reqwest::StatusCode::OK);

    let patched = client
        .patch(format!("{live_base}/api/v2/lan/stories/{story_id}/settings"))
        .bearer_auth(&token)
        .json(&json!({ "explicit_mode": true, "literary_style": "noir" }))
        .send()
        .await
        .unwrap();
    assert_eq!(patched.status(), reqwest::StatusCode::OK);
    let patched_json: Value = patched.json().await.unwrap();
    assert_eq!(patched_json["settings"]["explicit_mode"], true);
    assert_eq!(patched_json["settings"]["literary_style"], "noir");

    let user_turn = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/messages"))
        .bearer_auth(&token)
        .json(&json!({
            "content": "Osservo le calli avvolte nella nebbia.",
            "use_simulation": true
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(user_turn.status(), reqwest::StatusCode::OK);
    let turn_json: Value = user_turn.json().await.unwrap();
    assert_eq!(turn_json["simulated"], true);
    assert_eq!(turn_json["story"]["messages"].as_array().unwrap().len(), 3);

    // 7b. Endpoint protetto POST /api/v2/lan/stories/{id}/lore-event:
    //     - 401 senza Bearer token
    //     - creazione voce Lorebook + lancio evento simulato -> 200 OK + SSE event_triggered
    let unauth_lore = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/lore-event"))
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth_lore.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 7b-bis. Endpoint protetto POST /api/v2/lan/stories/{id}/memory/regenerate:
    //         - 401 senza Bearer token (nessun bypass su loopback)
    //         - 200 autenticato in modalità simulata con memoria italiana rigenerata
    let unauth_regen_mem = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/memory/regenerate"))
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth_regen_mem.status(), reqwest::StatusCode::UNAUTHORIZED);

    let auth_regen_mem = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/memory/regenerate"))
        .bearer_auth(&token)
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(auth_regen_mem.status(), reqwest::StatusCode::OK);
    let regen_mem_json: Value = auth_regen_mem.json().await.unwrap();
    assert!(regen_mem_json["summary"]
        .as_str()
        .unwrap_or("")
        .contains("Sintesi aggiornata"));

    let added_lore = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/lorebook"))
        .bearer_auth(&token)
        .json(&json!({
            "title": "Chiave d'ottone",
            "keywords": ["chiave", "ottone"],
            "content": "Apre la vecchia rimessa sul canale.",
            "enabled": true,
            "always_active": false
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(added_lore.status(), reqwest::StatusCode::OK);

    let lore_ev_resp = client
        .post(format!("{live_base}/api/v2/lan/stories/{story_id}/lore-event"))
        .bearer_auth(&token)
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(lore_ev_resp.status(), reqwest::StatusCode::OK);
    let lore_ev_json: Value = lore_ev_resp.json().await.unwrap();
    assert_eq!(lore_ev_json["simulated"], true);
    assert_eq!(lore_ev_json["story"]["messages"].as_array().unwrap().len(), 4);

    // 7c. Endpoint protetto POST /api/v2/lan/stories/{id}/messages/{msg_id}/lorebook:
    //     - 401 senza Bearer token
    //     - 409 DIRECTOR_NOT_READY senza Regista in esecuzione (use_simulation=false)
    //     - 200 OK in modalità simulata -> crea voce Lorebook nel DB della storia
    let msg_id_for_lore = lore_ev_json["story"]["messages"][2]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let unauth_extract = client
        .post(format!(
            "{live_base}/api/v2/lan/stories/{story_id}/messages/{msg_id_for_lore}/lorebook"
        ))
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth_extract.status(), reqwest::StatusCode::UNAUTHORIZED);

    let not_ready_extract = client
        .post(format!(
            "{live_base}/api/v2/lan/stories/{story_id}/messages/{msg_id_for_lore}/lorebook"
        ))
        .bearer_auth(&token)
        .json(&json!({ "use_simulation": false }))
        .send()
        .await
        .unwrap();
    assert_eq!(not_ready_extract.status(), reqwest::StatusCode::CONFLICT);

    let sim_extract = client
        .post(format!(
            "{live_base}/api/v2/lan/stories/{story_id}/messages/{msg_id_for_lore}/lorebook"
        ))
        .bearer_auth(&token)
        .json(&json!({ "use_simulation": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(sim_extract.status(), reqwest::StatusCode::OK);
    let extracted_entry: Value = sim_extract.json().await.unwrap();
    assert!(!extracted_entry["title"].as_str().unwrap().is_empty());
    assert!(!extracted_entry["keywords"].as_array().unwrap().is_empty());
    assert!(extracted_entry["content"]
        .as_str()
        .unwrap()
        .contains("Risposta simulata")
        || !extracted_entry["content"].as_str().unwrap().is_empty());

    let mut collected = String::new();
    let deadline = tokio::time::sleep(Duration::from_secs(2));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => break,
            chunk = sse_stream.next() => {
                if let Some(Ok(bytes)) = chunk {
                    collected.push_str(&String::from_utf8_lossy(&bytes));
                    if collected.contains("event: chat_stream")
                        && collected.contains("event: story_updated")
                        && collected.contains("event_triggered")
                    {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
    }
    assert!(
        collected.contains("event: chat_stream"),
        "SSE deve trasmettere eventi chat_stream, ricevuto: {collected}"
    );
    assert!(
        collected.contains("event: story_updated"),
        "SSE deve trasmettere eventi story_updated, ricevuto: {collected}"
    );

    // 8. Disconnessione dispositivo dal PC revoca il token immediatamente
    let after_disc = lan.disconnect_device(&device_id);
    assert_eq!(after_disc.active_sessions, 0);

    let after_revoked = client
        .get(format!("{live_base}/api/v2/lan/stories"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(after_revoked.status(), reqwest::StatusCode::UNAUTHORIZED);

    lan.stop_sync();
    server_task.abort();
}

#[tokio::test]
async fn acceptance_lan_persistent_pairing_auto_start_and_server_paused_sse() {
    let ws = TempWorkspace::new("lan_persist_e2e");
    ws.paths.ensure_directories().expect("ensure dirs");
    let (db_raw, _) = DatabaseManager::open_and_migrate(&ws.paths).expect("open db");
    let db = Arc::new(db_raw);
    let orch = Arc::new(DualAIOrchestrator::new(
        ws.paths.runtime_dir.clone(),
        Arc::clone(&db),
    ));
    let events = Arc::new(SharedEventHub::new());
    let lan = LanServerManager::new(Arc::clone(&db), Arc::clone(&orch), Arc::clone(&events));

    // Di default auto_start è spento
    assert!(!lan.status().auto_start);

    // Scegliamo una porta manuale libera per simulare riavvio sullo stesso indirizzo
    let probe = TcpListener::bind(("127.0.0.1", 0)).await.expect("probe port");
    let chosen_port = probe.local_addr().unwrap().port();
    drop(probe);

    lan.set_port_config("manual", Some(chosen_port))
        .await
        .expect("set manual port");
    let after_auto = lan.set_auto_start(true).expect("enable auto_start");
    assert!(after_auto.auto_start);

    let enabled = lan.set_enabled(true).await.expect("enable lan");
    assert_eq!(enabled.active_port, chosen_port);
    let live_base = format!("https://127.0.0.1:{chosen_port}");
    // La verifica della chiave del PC è provata a parte in lan_tls; qui contano i percorsi.
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();

    // Abbiniamo uno smartphone
    let pin = enabled.pin_display.replace('-', "");
    let pair_resp = client
        .post(format!("{live_base}/api/v2/lan/pair"))
        .json(&json!({
            "pin": pin,
            "device_name": "Samsung Galaxy S25",
            "android_sdk": 35
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(pair_resp.status(), reqwest::StatusCode::OK);
    let pair_json: Value = pair_resp.json().await.unwrap();
    let token = pair_json["session_token"].as_str().unwrap().to_string();
    let device_id = pair_json["device_id"].as_str().unwrap().to_string();
    assert_eq!(pair_json["expires_in_seconds"], 0);

    // Rigenerare il PIN mantiene valido il telefono già abbinato
    lan.regenerate_pin(Some("998877")).expect("regen pin");
    let boot_after_pin = client
        .get(format!("{live_base}/api/v2/lan/bootstrap"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(boot_after_pin.status(), reqwest::StatusCode::OK);

    // Apriamo lo stream SSE e spegniamo il server (simula chiusura PC): deve emettere server_paused e NON session_revoked
    let sse_resp = client
        .get(format!("{live_base}/api/v2/lan/events"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), reqwest::StatusCode::OK);
    let mut sse_stream = sse_resp.bytes_stream();

    lan.stop_sync();

    let mut sse_text = String::new();
    let deadline = tokio::time::sleep(Duration::from_secs(2));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => break,
            chunk = sse_stream.next() => {
                if let Some(Ok(bytes)) = chunk {
                    sse_text.push_str(&String::from_utf8_lossy(&bytes));
                    if sse_text.contains("event: server_paused") {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
    }
    assert!(
        sse_text.contains("event: server_paused"),
        "stop_sync deve inviare event: server_paused, ricevuto: {sse_text}"
    );
    assert!(
        !sse_text.contains("event: session_revoked"),
        "stop_sync NON deve inviare event: session_revoked, ricevuto: {sse_text}"
    );

    // Breve attesa rilascio porta e simulazione riavvio completo del programma PC
    drop(sse_stream);
    drop(lan);
    tokio::time::sleep(Duration::from_millis(120)).await;

    let events2 = Arc::new(SharedEventHub::new());
    let lan2 = LanServerManager::new(Arc::clone(&db), Arc::clone(&orch), Arc::clone(&events2));
    assert!(lan2.status().auto_start);
    assert_eq!(lan2.status().active_sessions, 1);

    // Avvio automatico all'apertura del PC
    lan2.maybe_auto_start().await;
    let status2 = lan2.status();
    assert!(status2.enabled);
    assert!(status2.running);
    assert_eq!(status2.active_port, chosen_port);

    // Lo stesso token salvato sullo smartphone si ricollega subito senza QR né PIN!
    let boot_after_restart = client
        .get(format!("{live_base}/api/v2/lan/bootstrap"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(boot_after_restart.status(), reqwest::StatusCode::OK);

    // Rimozione esplicita dal PC invalida il token definitivamente
    let after_disc = lan2.disconnect_device(&device_id);
    assert_eq!(after_disc.active_sessions, 0);
    let boot_after_disc = client
        .get(format!("{live_base}/api/v2/lan/bootstrap"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(boot_after_disc.status(), reqwest::StatusCode::UNAUTHORIZED);

    lan2.stop_sync();
}
