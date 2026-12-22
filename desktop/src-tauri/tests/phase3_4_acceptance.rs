use ai_chara_play_lib::story_history::DirectorBase;
use ai_chara_play_lib::commands::build_app_info;
use ai_chara_play_lib::db::{DatabaseManager, MemoryUpdateInput};
use ai_chara_play_lib::llama_orchestrator::{
    build_llama_args, extract_director_memory_json, request_director_completion_from_url,
    stream_chat_completion_from_url, DualAIOrchestrator, ACTOR_CONTEXT_TOKENS, ACTOR_HOST,
    ACTOR_PORT, DIRECTOR_CONTEXT_TOKENS, DIRECTOR_HOST, DIRECTOR_PORT,
};
use ai_chara_play_lib::model_manager::{
    is_valid_gguf_file, ModelManager, RECOMMENDED_CATALOG,
};
use ai_chara_play_lib::portable::PortablePaths;
use ai_chara_play_lib::prompt_builder::{
    build_actor_prompt, build_director_prompt, DEFAULT_DIRECTOR_RECENT_TURNS,
};
use ai_chara_play_lib::runtime_manager::{
    find_llama_server_binary, safe_extract_zip, select_windows_release_assets, RuntimeManager,
};
use serde_json::json;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use zip::write::SimpleFileOptions;

static P34_SEQ: AtomicU64 = AtomicU64::new(1);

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
        let seq = P34_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ai_chara_play_p34_accept_{label}_{}_{}_{}",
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

#[test]
fn acceptance_model_catalog_scan_import_activate_and_safe_delete() {
    let ws = TempWorkspace::new("models");
    let (db_raw, _) = DatabaseManager::open_and_migrate(&ws.paths).expect("open db");
    let db = Arc::new(db_raw);
    let mgr = ModelManager::new(ws.paths.models_dir.clone(), Arc::clone(&db));

    assert_eq!(RECOMMENDED_CATALOG.len(), 6);

    // Put one catalog model inside models/
    let actor_path = ws
        .paths
        .models_dir
        .join("TheDrummer_Cydonia-24B-v4.3-IQ4_XS.gguf");
    {
        let mut f = File::create(&actor_path).unwrap();
        f.write_all(b"GGUF_TEST_ACTOR").unwrap();
    }
    assert!(is_valid_gguf_file(&actor_path));

    // Put one external local director model outside models/
    let external_dir = ws.root.join("external_models");
    fs::create_dir_all(&external_dir).unwrap();
    let ext_dir_gguf = external_dir.join("mio_regista.gguf");
    {
        let mut f = File::create(&ext_dir_gguf).unwrap();
        f.write_all(b"GGUF_TEST_DIRECTOR").unwrap();
    }

    mgr.scan_models_directory().expect("scan");
    let ext_rec = mgr
        .import_local_model(&ext_dir_gguf.to_string_lossy(), "director", Some("Mio Regista"))
        .expect("import external");

    db.set_active_model("cydonia-24b-v43-iq4xs", "actor")
        .expect("activate actor")
        .expect("actor exists");
    db.set_active_model(&ext_rec.id, "director")
        .expect("activate director")
        .expect("director exists");

    let view = mgr.get_catalog_view().expect("catalog view");
    // 6 voci del catalogo + 1 modello esterno importato
    assert_eq!(view.len(), RECOMMENDED_CATALOG.len() + 1);
    let actor_view = view
        .iter()
        .find(|v| v.id == "cydonia-24b-v43-iq4xs")
        .unwrap();
    assert_eq!(actor_view.status, "active");
    assert!(actor_view.in_models_dir);

    let ext_view = view.iter().find(|v| v.id == ext_rec.id).unwrap();
    assert_eq!(ext_view.status, "active");
    assert!(!ext_view.in_models_dir);

    // Deleting external model must NOT remove the file outside models/
    let del_ext = mgr.delete_model(&ext_rec.id).expect("delete external");
    assert!(!del_ext.file_deleted);
    assert!(ext_dir_gguf.is_file());

    // Deleting catalog model inside models/ MUST delete file from disk
    let del_actor = mgr
        .delete_model("cydonia-24b-v43-iq4xs")
        .expect("delete internal");
    assert!(del_actor.file_deleted);
    assert!(!actor_path.exists());
}

#[tokio::test]
async fn acceptance_runtime_orchestrator_metadata_and_app_info() {
    let ws = TempWorkspace::new("orch");
    let (db_raw, rep) = DatabaseManager::open_and_migrate(&ws.paths).expect("open db");
    let db = Arc::new(db_raw);

    let rt_mgr = RuntimeManager::new(ws.paths.runtime_dir.clone());
    assert_eq!(rt_mgr.get_status().status, "missing");

    // Extract dummy runtime zips into runtime/cuda and runtime/cpu
    let tmp_zips = ws.root.join("zips");
    fs::create_dir_all(&tmp_zips).unwrap();
    let cuda_zip = tmp_zips.join("cuda.zip");
    {
        let f = File::create(&cuda_zip).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        zw.start_file("llama-server.exe", SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"MZ").unwrap();
        zw.finish().unwrap();
    }
    safe_extract_zip(&cuda_zip, &ws.paths.runtime_dir.join("cuda")).expect("extract cuda");
    assert_eq!(rt_mgr.get_status().status, "partial");

    safe_extract_zip(&cuda_zip, &ws.paths.runtime_dir.join("cpu")).expect("extract cpu");
    assert_eq!(rt_mgr.get_status().status, "ready");
    assert!(find_llama_server_binary(&ws.paths.runtime_dir, "actor").is_some());
    assert!(find_llama_server_binary(&ws.paths.runtime_dir, "vision").is_some());
    assert!(find_llama_server_binary(&ws.paths.runtime_dir, "director").is_some());

    // Orchestrator syncs metadata cleanly without spawning real binary
    let orch = DualAIOrchestrator::new(ws.paths.runtime_dir.clone(), Arc::clone(&db));
    let snap = orch.status_snapshot();
    assert_eq!(snap.actor.status, "missing_model");
    assert_eq!(snap.director.status, "missing_model");

    // Start role with no active model returns missing_model without crashing
    let start_actor = orch.start_role("actor").await.expect("start_role");
    assert_eq!(start_actor.status, "missing_model");

    // Disable director -> disabled status reflected in AppInfo
    db.set_director_enabled(false).unwrap();
    let start_dir = orch.start_role("director").await.expect("start_dir");
    assert_eq!(start_dir.status, "disabled");

    let app_info = build_app_info(&ws.paths, &rep, false, Some(&orch.status_snapshot()));
    let json = serde_json::to_value(&app_info).unwrap();
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(json["dual_ai"]["actor_status"], "missing_model");
    assert_eq!(json["dual_ai"]["director_status"], "disabled");

    // Verify clean uninstall_runtime leaves 0 traces and syncs orchestrator metadata to missing_runtime
    let uninst = rt_mgr.uninstall_runtime().expect("uninstall runtime");
    assert!(uninst.uninstalled);
    assert_eq!(uninst.runtime_status.status, "missing");
    orch.sync_metadata();
    let snap_after = orch.status_snapshot();
    assert_eq!(snap_after.actor.status, "missing_runtime");

    // Verify CLI args separation
    let a_args = build_llama_args(
        &ws.paths.models_dir.join("a.gguf"),
        "actor",
        ACTOR_HOST,
        ACTOR_PORT,
        ACTOR_CONTEXT_TOKENS,
        6,
    );
    assert!(a_args.contains(&"999".to_string()));
    let d_args = build_llama_args(
        &ws.paths.models_dir.join("d.gguf"),
        "director",
        DIRECTOR_HOST,
        DIRECTOR_PORT,
        DIRECTOR_CONTEXT_TOKENS,
        6,
    );
    assert!(d_args.contains(&"0".to_string()));

    // Verify release asset selector handles empty/non-windows gracefully
    assert!(select_windows_release_assets(&[json!({"tag_name": "b1", "assets": []})]).is_none());
}

#[tokio::test]
async fn acceptance_prompt_builder_streaming_and_director_memory_pipeline() {
    let ws = TempWorkspace::new("stream");
    let (db_raw, _) = DatabaseManager::open_and_migrate(&ws.paths).expect("open db");
    let db = Arc::new(db_raw);

    let story = db.get_story("story_venezia_01").expect("story");
    let personas = db.list_personas().expect("personas");
    let characters = db.list_characters().expect("characters");
    let scenarios = db.list_scenarios().expect("scenarios");

    let user_persona = personas
        .iter()
        .find(|p| p.id == story.user_persona_id)
        .unwrap();
    let speaker = db
        .pick_speaker_for_story("story_venezia_01", None)
        .expect("speaker");
    let active_chars: Vec<_> = story
        .active_character_ids
        .iter()
        .filter_map(|id| characters.iter().find(|c| &c.id == id).cloned())
        .collect();
    let scenario = scenarios.iter().find(|s| Some(&s.id) == story.scenario_id.as_ref());

    let built = build_actor_prompt(
        &story,
        &speaker,
        &active_chars,
        user_persona,
        &personas,
        scenario,
        ACTOR_CONTEXT_TOKENS,
    );
    assert_eq!(built.messages[0].role, "system");
    assert!(built.messages[0].content.contains("Matteo Ferri"));
    assert!(built.messages[0].content.contains("Giulia Visconti"));
    assert!(built.activated_lore_ids.contains(&"lore_01".to_string()));
    assert!(built.activated_lore_ids.contains(&"lore_02".to_string()));

    // Spin up mock Actor SSE + Director JSON server
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        // 1st request: Actor SSE
        {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 8192];
            let _ = sock.read(&mut buf).await;
            let sse = concat!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"*Elena si avvicinò.* \"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"«Ascoltami bene.»\"}}]}\n\n",
                "data: [DONE]\n\n"
            );
            sock.write_all(sse.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        }
        // 2nd request: Director JSON
        {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 8192];
            let _ = sock.read(&mut buf).await;
            let body = json!({
                "choices": [{
                    "message": {
                        "content": "{\"summary\":\"Elena ha chiesto a Matteo di ascoltarla riguardo al diario.\",\"director_notes\":\"Mantenere tono gotico e sospetto.\"}"
                    }
                }]
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        }
    });

    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let url = format!("http://{addr}/v1/chat/completions");

    let ai_msg = db
        .append_message(
            "story_venezia_01",
            "assistant",
            &speaker.id,
            &speaker.name,
            &speaker.avatar_initials,
            &speaker.avatar_accent,
            "",
        )
        .unwrap();

    let cancel = AtomicBool::new(false);
    let mut deltas = Vec::new();
    let full_text = stream_chat_completion_from_url(&client, &url, &built, &cancel, |d| {
        deltas.push(d.to_string());
    })
    .await
    .expect("stream actor");
    assert_eq!(full_text, "*Elena si avvicinò.* «Ascoltami bene.»");
    assert_eq!(deltas.len(), 2);

    db.update_message_variant_text("story_venezia_01", &ai_msg.id, 0, &full_text)
        .unwrap();

    let updated_story = db.get_story("story_venezia_01").unwrap();
    let dir_msgs = build_director_prompt(&updated_story, DEFAULT_DIRECTOR_RECENT_TURNS);
    let dir_raw = request_director_completion_from_url(&client, &url, &dir_msgs)
        .await
        .expect("director response");
    let (new_sum, new_notes) = extract_director_memory_json(
        &dir_raw,
        &updated_story.memory.summary,
        &updated_story.memory.director_notes,
    )
    .unwrap();
    let base = DirectorBase::from_story(&db.get_story("story_venezia_01").unwrap());
    let mem_saved = db
        .apply_director_result("story_venezia_01", &base, &new_sum, &new_notes, None)
        .unwrap()
        .memory
        .expect("memory updated");
    assert!(mem_saved.summary.contains("Elena ha chiesto a Matteo"));

    // Locked memory is preserved
    db.update_memory(
        "story_venezia_01",
        MemoryUpdateInput {
            summary: mem_saved.summary.clone(),
            director_notes: mem_saved.director_notes.clone(),
            locked_by_user: Some(true),
        },
    )
    .unwrap();
    let base = DirectorBase::from_story(&db.get_story("story_venezia_01").unwrap());
    assert!(db
        .apply_director_result("story_venezia_01", &base, "Overwrite", "Overwrite", None)
        .unwrap()
        .memory
        .is_none());

    server.await.unwrap();
}
