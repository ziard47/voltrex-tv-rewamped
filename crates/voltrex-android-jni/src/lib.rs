use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jstring};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use voltrex_core::{Channel, ChannelProvider, Storage, StreamAvailability, TvGardenProvider};

struct AndroidCoreState {
    rt: tokio::runtime::Runtime,
    provider: TvGardenProvider,
    storage: Mutex<Storage>,
}

static CORE: OnceLock<AndroidCoreState> = OnceLock::new();

fn to_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn get_string(env: &mut JNIEnv, js: JString) -> Option<String> {
    env.get_string(&js).ok().map(|s| s.into())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
) -> jstring {
    let Some(dir) = get_string(&mut env, data_dir) else {
        return to_jstring(&mut env, r#"{"ok":false,"error":"invalid dataDir"}"#);
    };

    if CORE.get().is_some() {
        return to_jstring(&mut env, r#"{"ok":true}"#);
    }

    let db_path = PathBuf::from(dir).join("voltrex_tv.db");
    let storage = match Storage::open_path(&db_path) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &format!(r#"{{"ok":false,"error":"{e}"}}"#)),
    };
    let provider = match TvGardenProvider::new() {
        Ok(p) => p,
        Err(e) => return to_jstring(&mut env, &format!(r#"{{"ok":false,"error":"{e}"}}"#)),
    };
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(2)
        .build()
    {
        Ok(r) => r,
        Err(e) => return to_jstring(&mut env, &format!(r#"{{"ok":false,"error":"{e}"}}"#)),
    };

    let _ = CORE.set(AndroidCoreState {
        rt,
        provider,
        storage: Mutex::new(storage),
    });

    to_jstring(&mut env, r#"{"ok":true}"#)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetCachedCountries(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "[]");
    };
    let list = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.load_countries().ok())
        .unwrap_or_default();
    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeSyncCountries(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, r#"{"items":[],"error":"Core not initialized"}"#);
    };
    let res = core.rt.block_on(core.provider.fetch_countries());
    match res {
        Ok(countries) => {
            let loaded = if let Ok(mut s) = core.storage.lock() {
                let _ = s.upsert_countries(&countries);
                s.load_countries().unwrap_or(countries)
            } else {
                countries
            };
            let payload = serde_json::json!({ "items": loaded, "error": serde_json::Value::Null });
            to_jstring(&mut env, &payload.to_string())
        }
        Err(e) => {
            let cached = core
                .storage
                .lock()
                .ok()
                .and_then(|s| s.load_countries().ok())
                .unwrap_or_default();
            let payload = serde_json::json!({ "items": cached, "error": e.to_string() });
            to_jstring(&mut env, &payload.to_string())
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetCachedChannels(
    mut env: JNIEnv,
    _class: JClass,
    country_code: JString,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "[]");
    };
    let Some(code) = get_string(&mut env, country_code) else {
        return to_jstring(&mut env, "[]");
    };
    let list = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.load_channels_for_country(&code).ok())
        .unwrap_or_default();
    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeSyncChannels(
    mut env: JNIEnv,
    _class: JClass,
    country_code: JString,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, r#"{"items":[],"error":"Core not initialized"}"#);
    };
    let Some(code) = get_string(&mut env, country_code) else {
        return to_jstring(&mut env, r#"{"items":[],"error":"Invalid country code"}"#);
    };
    let res = core.rt.block_on(core.provider.fetch_channels_for_country(&code));
    match res {
        Ok(channels) => {
            if let Ok(mut s) = core.storage.lock() {
                let _ = s.upsert_channels_for_country(&code, &channels);
            }
            let payload = serde_json::json!({ "items": channels, "error": serde_json::Value::Null });
            to_jstring(&mut env, &payload.to_string())
        }
        Err(e) => {
            let cached = core
                .storage
                .lock()
                .ok()
                .and_then(|s| s.load_channels_for_country(&code).ok())
                .unwrap_or_default();
            let payload = serde_json::json!({ "items": cached, "error": e.to_string() });
            to_jstring(&mut env, &payload.to_string())
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeFetchAllChannels(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, r#"{"items":[],"error":"Core not initialized"}"#);
    };
    match core.rt.block_on(core.provider.fetch_all_channels()) {
        Ok(channels) => {
            let payload = serde_json::json!({ "items": channels, "error": serde_json::Value::Null });
            to_jstring(&mut env, &payload.to_string())
        }
        Err(e) => {
            let payload = serde_json::json!({ "items": [], "error": e.to_string() });
            to_jstring(&mut env, &payload.to_string())
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeFetchChannelsByCategory(
    mut env: JNIEnv,
    _class: JClass,
    category: JString,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, r#"{"items":[],"error":"Core not initialized"}"#);
    };
    let Some(cat) = get_string(&mut env, category) else {
        return to_jstring(&mut env, r#"{"items":[],"error":"Invalid category"}"#);
    };
    match core.rt.block_on(core.provider.fetch_channels_by_category(&cat)) {
        Ok(channels) => {
            let payload = serde_json::json!({ "items": channels, "error": serde_json::Value::Null });
            to_jstring(&mut env, &payload.to_string())
        }
        Err(e) => {
            let payload = serde_json::json!({ "items": [], "error": e.to_string() });
            to_jstring(&mut env, &payload.to_string())
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetFavouriteIds(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "[]");
    };
    let ids: Vec<String> = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.load_favourite_ids().ok())
        .map(|set| set.into_iter().collect())
        .unwrap_or_default();
    let json = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeToggleFavourite(
    mut env: JNIEnv,
    _class: JClass,
    channel_id: JString,
) -> jboolean {
    let Some(core) = CORE.get() else {
        return 0;
    };
    let Some(id) = get_string(&mut env, channel_id) else {
        return 0;
    };
    let is_fav = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.toggle_favourite(&id).ok())
        .unwrap_or(false);
    u8::from(is_fav)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetFavouriteCountryCodes(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "[]");
    };
    let codes: Vec<String> = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.load_favourite_country_codes().ok())
        .map(|set| set.into_iter().collect())
        .unwrap_or_default();
    let json = serde_json::to_string(&codes).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeToggleCountryFavourite(
    mut env: JNIEnv,
    _class: JClass,
    country_code: JString,
) -> jboolean {
    let Some(core) = CORE.get() else {
        return 0;
    };
    let Some(code) = get_string(&mut env, country_code) else {
        return 0;
    };
    let is_fav = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.toggle_country_favourite(&code).ok())
        .unwrap_or(false);
    u8::from(is_fav)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetFavouriteChannels(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "[]");
    };
    let channels = core
        .storage
        .lock()
        .ok()
        .and_then(|s| {
            let ids: Vec<String> = s.load_favourite_ids().ok()?.into_iter().collect();
            s.load_channels_by_ids(&ids).ok()
        })
        .unwrap_or_default();
    let json = serde_json::to_string(&channels).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeRecordHistory(
    mut env: JNIEnv,
    _class: JClass,
    channel_json: JString,
) {
    let Some(core) = CORE.get() else {
        return;
    };
    let Some(json) = get_string(&mut env, channel_json) else {
        return;
    };
    if let Ok(ch) = serde_json::from_str::<Channel>(&json) {
        if let Ok(s) = core.storage.lock() {
            let _ = s.record_playback_history(&ch);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetRecentChannels(
    mut env: JNIEnv,
    _class: JClass,
    limit: jint,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "[]");
    };
    let channels = core
        .storage
        .lock()
        .ok()
        .and_then(|s| {
            let hist = s.load_recent_history(limit.max(1) as usize).ok()?;
            let ids: Vec<String> = hist.into_iter().map(|h| h.channel_id).collect();
            s.load_channels_by_ids(&ids).ok()
        })
        .unwrap_or_default();
    let json = serde_json::to_string(&channels).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&mut env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeSetAvailability(
    mut env: JNIEnv,
    _class: JClass,
    channel_id: JString,
    online: jboolean,
    reason: JString,
) {
    let Some(core) = CORE.get() else {
        return;
    };
    let Some(id) = get_string(&mut env, channel_id) else {
        return;
    };
    let reason_str = get_string(&mut env, reason).unwrap_or_default();
    let avail = if online != 0 {
        StreamAvailability::Online {
            checked_at: voltrex_core::now_unix_secs(),
            latency_ms: None,
        }
    } else {
        StreamAvailability::Offline {
            checked_at: voltrex_core::now_unix_secs(),
            reason: reason_str,
        }
    };
    if let Ok(s) = core.storage.lock() {
        let _ = s.set_availability(&id, &avail);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_voltrexdigital_voltrextv_core_VoltrexCoreBridge_nativeGetAvailabilityMap(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let Some(core) = CORE.get() else {
        return to_jstring(&mut env, "{}");
    };
    let map = core
        .storage
        .lock()
        .ok()
        .and_then(|s| s.load_availability_map().ok())
        .unwrap_or_default();
    let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string());
    to_jstring(&mut env, &json)
}
