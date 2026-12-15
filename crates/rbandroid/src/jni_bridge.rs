//! JNI exports matching `object RbPlayer` in player/. Kotlin declares them as instance methods
//! on the singleton, so every entry point receives the singleton as `jobject`.
//!
//! jni 0.22 hands native methods an [`EnvUnowned`]; the usable `Env` is borrowed inside
//! `with_env`, which also catches panics so nothing unwinds into the JVM. Heavy work (audio
//! decoding) happens on the calling thread here; the render thread only receives ready objects.

use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::Arc;

use jni::errors::LogContextErrorAndDefault;
use jni::objects::{JClass, JMethodID, JObject, JObjectArray, JString};
use jni::refs::Global;
use jni::sys::{jboolean, jfloat, jint, JNI_FALSE, JNI_TRUE};
use jni::JValue;
use jni::{EnvUnowned, Outcome};
use ndk::native_window::NativeWindow;
use ndk_sys::{AInputEvent_release, AMotionEvent_fromJava, ANativeWindow_fromSurface};

/// JVM handle captured at `nativeInit`, for render-thread upcalls into the
/// SoundPool hit-sound player.
static JAVA_VM: std::sync::OnceLock<jni::vm::JavaVM> = std::sync::OnceLock::new();

/// Process-lifetime global reference backing the raw context pointer stored by `ndk-context`.
static ANDROID_CONTEXT_REF: std::sync::OnceLock<Global<JObject<'static>>> =
    std::sync::OnceLock::new();

/// The registered `HitSfxPlayer` object (Kotlin singleton) and its resolved method id, or none
/// before install. Keeping the method id avoids a class and method lookup on every hit.
struct RegisteredHitPlayer {
    // A cached JMethodID stays valid only while its declaring class remains loaded.
    _class: Global<JClass<'static>>,
    player: Global<JObject<'static>>,
    play_hit: JMethodID,
}

static HIT_SFX_PLAYER: std::sync::Mutex<Option<RegisteredHitPlayer>> = std::sync::Mutex::new(None);

/// Upcall failures are expected to be impossible after registration; log the first
/// one only so a broken player cannot spam the log on every hit.
static HIT_POOL_UPCALL_FAILED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

use crate::input::ffi::decode_motion_event;
use crate::input::OwnedNativeEvent;
use crate::shell::{self, Command};
use crate::skin;
use crate::song;

/// Song cards and the result screen use the same seven grades.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeRankIndex(
    _env: EnvUnowned<'_>,
    _this: JObject<'_>,
    basis_points: jint,
) -> jint {
    rbsim::score::ResultRate::from_basis_points(basis_points.clamp(0, 10_000) as u16).rank() as jint
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeCardComplete<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    directory: JString<'local>,
    diff: JString<'local>,
    records: JString<'local>,
    dual: jboolean,
) -> jboolean {
    let Some(records) = java_string(&mut env, &records) else {
        return JNI_FALSE;
    };
    let records = PathBuf::from(records);
    if !records.is_dir() {
        return JNI_FALSE;
    }
    let Some(dir) = java_string(&mut env, &directory) else {
        return JNI_FALSE;
    };
    let Some(diff) = java_string(&mut env, &diff) else {
        return JNI_FALSE;
    };
    let dir = PathBuf::from(dir);
    let result = song::load_dir(&dir, &diff).and_then(|song| {
        let paths = crate::collection::record_paths(&records, &dir, &diff, &song.chart);
        crate::collection::card_complete(&paths, &song.chart, dual != JNI_FALSE)
            .map_err(|e| e.to_string())
    });
    if result.unwrap_or(false) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSkillTenths(
    _env: EnvUnowned<'_>,
    _this: JObject<'_>,
    coefficient: jint,
    score: jint,
    combo: jint,
    units: jint,
    targets: jint,
    launches: jint,
) -> jint {
    rbsim::score::skill_tenths(
        coefficient.clamp(0, i32::from(u16::MAX)) as u16,
        score.max(0) as u32,
        combo.max(0) as u32,
        units.max(0) as u32,
        targets.max(0) as u32,
        launches.max(0) as u32,
    ) as jint
}

/// Reads a Java byte array fully; the skin assets are a few hundred kilobytes, small enough
/// to copy through JNI once at startup. JNI errors and panics become `None`, never an abort.
fn java_bytes(env: &mut EnvUnowned<'_>, array: &jni::objects::JByteArray<'_>) -> Option<Vec<u8>> {
    env.with_env(|env| -> jni::errors::Result<Option<Vec<u8>>> {
        // SAFETY: read-only access (`NoCopyBack`); the array is not mutated by anyone else
        // while this call runs, and only one guard exists at a time.
        let elements = unsafe { array.get_elements(env, jni::objects::ReleaseMode::NoCopyBack)? };
        // `jbyte` is `i8`; the PNG bytes are bit-copied, so reinterpret them.
        Ok(Some(elements.iter().map(|byte| *byte as u8).collect()))
    })
    .resolve_with::<LogContextErrorAndDefault, _>(|| "reading a Java byte array".to_owned())
}

/// Builds a Java string for a value produced outside the env (panics inside are caught by
/// `with_env`). A failed allocation returns null, which the Kotlin declarations accept.
fn json_string<'local, T: serde::Serialize>(
    env: &mut EnvUnowned<'local>,
    value: &T,
) -> JString<'local> {
    let text = serde_json::to_string(value)
        .unwrap_or_else(|e| format!("{{\"ok\":false,\"error\":{e:?}}}"));
    rust_string(env, &text, "building a Java JSON string")
}

fn rust_string<'local>(
    env: &mut EnvUnowned<'local>,
    text: &str,
    context: &'static str,
) -> JString<'local> {
    env.with_env(|env| env.new_string(text))
        .resolve_with::<LogContextErrorAndDefault, _>(|| context.to_owned())
}

fn java_string(env: &mut EnvUnowned<'_>, value: &JString<'_>) -> Option<String> {
    env.with_env(|env| value.try_to_string(env).map(Some))
        .resolve_with::<LogContextErrorAndDefault, _>(|| "reading a Java string".to_owned())
}

fn string_error<'local>(env: &mut EnvUnowned<'local>, message: &str) -> JString<'local> {
    json_string(env, &serde_json::json!({"ok": false, "error": message}))
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeVersion<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> JString<'local> {
    let text = format!("rbandroid {}", env!("CARGO_PKG_VERSION"));
    rust_string(&mut env, &text, "nativeVersion")
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeInit<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    context: JObject<'local>,
) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("RecollectBeat")
            .with_max_level(log::LevelFilter::Info),
    );
    install_panic_hook();
    // cpal's AAudio host reads the Android context through ndk-context; it must be set before
    // any audio device is enumerated.
    let outcome = env
        .with_env(|env| {
            let vm = env.get_java_vm()?;
            let context_ref = env.new_global_ref(context)?;
            let context_raw = context_ref.as_raw();
            // SAFETY: `ANDROID_CONTEXT_REF` keeps the global reference alive for the process
            // lifetime, and `ndk-context` stores only the raw JVM/context pointers.
            if ANDROID_CONTEXT_REF.set(context_ref).is_ok() {
                unsafe {
                    ndk_context::initialize_android_context(vm.get_raw().cast(), context_raw.cast())
                };
            }
            let _ = JAVA_VM.set(vm);
            Ok::<_, jni::errors::Error>(())
        })
        .into_outcome();
    match outcome {
        Outcome::Ok(()) => {}
        Outcome::Err(error) => {
            log::error!("nativeInit: {error}");
            return;
        }
        Outcome::Panic(_) => {
            log::error!("nativeInit panicked");
            return;
        }
    }
    shell::init();
}

/// Release builds abort on panic, so the default stderr report never reaches logcat.
/// Record the panic location and payload before the process dies; a real-device crash then
/// has a concrete Rust site instead of an unexplained SIGABRT.
fn install_panic_hook() {
    use std::sync::Once;

    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let thread = std::thread::current();
            let thread_name = thread.name().unwrap_or("<unnamed>");
            let location = info.location().map_or_else(
                || "<unknown>".to_owned(),
                |location| {
                    format!(
                        "{}:{}:{}",
                        location.file(),
                        location.line(),
                        location.column()
                    )
                },
            );
            let payload = if let Some(message) = info.payload().downcast_ref::<&str>() {
                (*message).to_owned()
            } else if let Some(message) = info.payload().downcast_ref::<String>() {
                message.clone()
            } else {
                "<non-string panic payload>".to_owned()
            };
            log::error!(
                "rust panic on thread '{thread_name}' at {location}: {payload}\n{}",
                std::backtrace::Backtrace::force_capture()
            );
        }));
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetSurface<'local>(
    env: EnvUnowned<'local>,
    _this: JObject<'local>,
    surface: JObject<'local>,
) {
    shell::send(Command::SetSurface(native_window(env, surface)));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetSurfaceSize<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    width: jint,
    height: jint,
) {
    shell::send(Command::SetSurfaceSize(
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    ));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetResultSurface<'local>(
    env: EnvUnowned<'local>,
    _this: JObject<'local>,
    slot: jint,
    owner: jni::sys::jlong,
    surface: JObject<'local>,
) {
    shell::send(Command::SetResultSurface(
        slot as usize,
        owner,
        native_window(env, surface),
    ));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetCardSurface<'local>(
    env: EnvUnowned<'local>,
    _this: JObject<'local>,
    id: jni::sys::jlong,
    slot: jint,
    playing: jboolean,
    origin: jni::sys::jlong,
    surface: JObject<'local>,
) {
    shell::send(Command::SetCardSurface {
        id,
        slot,
        playing: playing != JNI_FALSE,
        origin: origin.max(0) as u128,
        window: native_window(env, surface),
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSkipResultEntrance(
    _env: EnvUnowned<'_>,
    _this: JObject<'_>,
) {
    shell::send(Command::SkipResultEntrance);
}

fn native_window<'local>(
    env: EnvUnowned<'local>,
    surface: JObject<'local>,
) -> Option<NativeWindow> {
    if surface.is_null() {
        None
    } else {
        // SAFETY: `surface` is a live android.view.Surface held by Kotlin for the duration of
        // this call; the returned window carries its own reference. The two `-sys` crates each
        // declare their own `JNINativeInterface_`, hence the cast between identical C types.
        let ptr = unsafe {
            ANativeWindow_fromSurface(env.as_raw() as *mut _, surface.as_raw() as *mut _)
        };
        NonNull::new(ptr).map(|ptr| {
            // SAFETY: non-null and acquired by ANativeWindow_fromSurface; we own that reference.
            unsafe { NativeWindow::from_ptr(ptr) }
        })
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeLoadSong<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    dir: JString<'local>,
    difficulty: JString<'local>,
    player_side: jint,
    hi_speed: jfloat,
    records_dir: JString<'local>,
    collection_enabled: jboolean,
    gauge_mode: JString<'local>,
    show_opponent: jboolean,
    autoplay: jboolean,
    judge_area_percent: jint,
) -> JString<'local> {
    let Some(dir) = java_string(&mut env, &dir) else {
        return string_error(&mut env, "invalid directory string");
    };
    let Some(difficulty) = java_string(&mut env, &difficulty) else {
        return string_error(&mut env, "invalid difficulty string");
    };
    let Some(records_dir) = java_string(&mut env, &records_dir) else {
        return string_error(&mut env, "invalid records directory string");
    };
    let Some(gauge_mode) = java_string(&mut env, &gauge_mode) else {
        return string_error(&mut env, "invalid gauge mode string");
    };
    let dir = PathBuf::from(dir);
    let records_dir = PathBuf::from(records_dir);
    let gauge_mode = match gauge_mode.as_str() {
        "hard" => rbsim::GaugeMode::Hard,
        _ => rbsim::GaugeMode::Standard,
    };
    let reply = song::load_dir(&dir, &difficulty).and_then(|loaded| {
        let paths = crate::collection::record_paths(&records_dir, &dir, &difficulty, &loaded.chart);
        let player_side = player_side.clamp(0, 2) as u8;
        let record_path = paths[usize::from(player_side)].clone();
        let other_record = (player_side < 2).then(|| paths[usize::from(1 - player_side)].clone());
        let info = rbviewer_core::ChartInfo::from_chart(&loaded.chart);
        let serial = shell::next_session_serial();
        let summary = serde_json::json!({
            "ok": true,
            "session": serial,
            "min_bpm": info.min_bpm.round() as i32,
            "max_bpm": info.max_bpm.round() as i32,
            "title": loaded.summary.title,
            "artist": loaded.summary.artist,
            "difficulty": loaded.summary.difficulty,
            "level": loaded.summary.level,
            "notes": loaded.summary.notes,
            "duration_s": loaded.summary.duration_s,
        });
        // Decoding is the slow part and happens here, on the caller's thread.
        let pcm = match loaded.audio_path.as_deref() {
            Some(path) => Some(Arc::new(
                rbaudio::decode_file(path).map_err(|e| format!("audio: {e}"))?,
            )),
            None => None,
        };
        let delivered = shell::send(Command::LoadSong(Box::new(shell::LoadSong {
            serial,
            loaded,
            record_path,
            other_record,
            collection_enabled: collection_enabled == JNI_TRUE,
            player_side,
            hi_speed,
            gauge_mode,
            show_opponent: show_opponent == JNI_TRUE,
            autoplay: autoplay == JNI_TRUE,
            judge_area_percent: judge_area_percent.clamp(
                i32::from(rbsim::JUDGE_AREA_MIN_PERCENT),
                i32::from(rbsim::JUDGE_AREA_MAX_PERCENT),
            ) as u16,
            pcm,
        })));
        Ok(if delivered {
            summary
        } else {
            serde_json::json!({"ok": false, "error": "render thread unavailable"})
        })
    });
    let reply = reply.unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}));
    json_string(&mut env, &reply)
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativePlay<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> jboolean {
    if shell::send(Command::Play) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// Installs judgement sound files. `keys` and `paths` are parallel Java arrays
/// (`hit_just`/`hit_great`/`hit_good`/`hit_correct`); each file is decoded now, off the audio
/// path, and atomically replaces that slot. Returns a JSON summary.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeInstallHitSfx<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    keys: JObjectArray<'local>,
    paths: JObjectArray<'local>,
) -> JString<'local> {
    let outcome = env
        .with_env(|env| -> Result<Vec<String>, jni::errors::Error> {
            let count = keys.len(env)?;
            let mut done = Vec::new();
            for index in 0..count {
                let key_obj = keys.get_element(env, index)?;
                let path_obj = paths.get_element(env, index)?;
                let key_jstr = unsafe { JString::from_raw(env, key_obj.as_raw()) };
                let path_jstr = unsafe { JString::from_raw(env, path_obj.as_raw()) };
                let key: String = key_jstr.try_to_string(env)?;
                let path: String = path_jstr.try_to_string(env)?;
                // The wrappers own the local refs `get_element` created and release them on drop.
                match rbaudio::decode_file(std::path::Path::new(&path)) {
                    Ok(pcm) => {
                        if let Ok(mut bank) = shell::sfx_bank().write() {
                            bank.insert(key.clone(), Arc::new(pcm));
                            done.push(key);
                        }
                    }
                    Err(error) => {
                        log::error!("hit sfx {key} decode failed: {error}");
                    }
                }
            }
            Ok(done)
        })
        .into_outcome();
    let reply = match outcome {
        Outcome::Ok(done) => serde_json::json!({"ok": true, "installed": done}),
        Outcome::Err(error) => serde_json::json!({"ok": false, "error": error.to_string()}),
        Outcome::Panic(_) => serde_json::json!({"ok": false, "error": "JNI operation panicked"}),
    };
    json_string(&mut env, &reply)
}

/// Registers the Kotlin `HitSfxPlayer` singleton the hit-sound thread calls back
/// into for one-shot judgement sounds (SoundPool low-latency path; see
/// `queue_hit_via_pool`). Registration also starts that thread.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetHitSfxPlayer<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    player: JObject<'local>,
) {
    let outcome = env
        .with_env(|env| -> Result<RegisteredHitPlayer, jni::errors::Error> {
            let class = env.get_object_class(&player)?;
            let play_hit = env.get_method_id(
                &class,
                jni::jni_str!("playHit"),
                jni::jni_sig!("(Ljava/lang/String;F)Z"),
            )?;
            let class = env.new_global_ref(class)?;
            let player = env.new_global_ref(player)?;
            Ok(RegisteredHitPlayer {
                _class: class,
                player,
                play_hit,
            })
        })
        .into_outcome();
    match outcome {
        Outcome::Ok(player) => {
            if let Ok(mut slot) = HIT_SFX_PLAYER.lock() {
                *slot = Some(player);
            }
            hit_queue();
        }
        Outcome::Err(error) => log::error!("hit sfx player registration failed: {error}"),
        Outcome::Panic(_) => log::error!("hit sfx player registration panicked"),
    }
}

/// One queued tap sound. `fallback` is the mixer bank entry, played by the hit
/// thread when SoundPool has no loaded slot or the upcall fails, so a hit never
/// goes silent because the fast path missed it.
struct HitPlayJob {
    key: String,
    gain: f32,
    fallback: Option<(Arc<rbaudio::Mixer>, Arc<rbaudio::Pcm>)>,
}

static HIT_QUEUE: std::sync::OnceLock<std::sync::mpsc::SyncSender<HitPlayJob>> =
    std::sync::OnceLock::new();

/// The job sender, starting the hit-sound thread on first use. The thread owns
/// the JVM attachment and every SoundPool upcall: doing those synchronously on
/// the render thread (attach checks, method lookup, SoundPool's binder call)
/// stalls the frame exactly on hits, which reads as tap stutter.
fn hit_queue() -> &'static std::sync::mpsc::SyncSender<HitPlayJob> {
    HIT_QUEUE.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<HitPlayJob>(256);
        if let Err(error) = std::thread::Builder::new()
            .name("rb-hit-sfx".into())
            .spawn(move || hit_sfx_thread(rx))
        {
            log::warn!("hit sfx thread spawn failed ({error}); taps stay on the mixer");
        }
        tx
    })
}

fn hit_sfx_thread(rx: std::sync::mpsc::Receiver<HitPlayJob>) {
    let Some(vm) = JAVA_VM.get() else {
        return;
    };
    // One permanent attachment for the thread's life; the callback ends only
    // when every sender is gone (processshutdown), which never happens here.
    let _ = vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
        raise_hit_thread_priority(env);
        while let Ok(job) = rx.recv() {
            play_hit_job(env, &job);
        }
        Ok(())
    });
}

/// Ask Android for the urgent-audio scheduling class on the hit-sound thread.
///
/// The thread only wakes to make one JNI call and one `SoundPool.play`; running it at the
/// default priority lets a busy render thread delay that wakeup by several milliseconds.
fn raise_hit_thread_priority(env: &mut jni::Env) {
    // android.os.Process.THREAD_PRIORITY_URGENT_AUDIO, falling back to
    // THREAD_PRIORITY_AUDIO on devices that refuse the top class for app-owned threads.
    for priority in [-19, -16] {
        let result = env.with_local_frame(8, |env| -> Result<(), jni::errors::Error> {
            if let Err(error) = env.call_static_method(
                jni::jni_str!("android/os/Process"),
                jni::jni_str!("setThreadPriority"),
                jni::jni_sig!("(I)V"),
                &[JValue::Int(priority)],
            ) {
                if env.exception_check() {
                    env.exception_clear();
                }
                return Err(error);
            }
            Ok(())
        });
        match result {
            Ok(()) => return,
            Err(error) => log::debug!("hit sfx thread priority {priority} refused: {error}"),
        }
    }
}

fn play_hit_job(env: &mut jni::Env, job: &HitPlayJob) {
    let sounded = hit_sfx_player_sounded(env, job);
    if !sounded {
        if let Some((mixer, pcm)) = &job.fallback {
            mixer.trigger_gain(Arc::clone(pcm), job.gain);
        }
    }
}

fn hit_sfx_player_sounded(env: &mut jni::Env, job: &HitPlayJob) -> bool {
    let Ok(slot) = HIT_SFX_PLAYER.lock() else {
        return false;
    };
    let Some(player) = slot.as_ref() else {
        return false;
    };
    env.with_local_frame(16, |env| -> Result<bool, jni::errors::Error> {
        let result = (|| -> Result<bool, jni::errors::Error> {
            let key_string = env.new_string(&job.key)?;
            let args = [
                JValue::Object(&key_string).as_jni(),
                JValue::Float(job.gain).as_jni(),
            ];
            // SAFETY: `play_hit` was resolved from the registered player's class at install
            // time, and `args` matches the `(Ljava/lang/String;F)Z` signature it was fetched
            // with.
            let value = unsafe {
                env.call_method_unchecked(
                    &player.player,
                    player.play_hit,
                    jni::signature::JavaType::Primitive(jni::signature::Primitive::Boolean),
                    &args,
                )?
            };
            value.z()
        })();
        match result {
            Ok(sounded) => Ok(sounded),
            Err(error) => {
                if env.exception_check() {
                    env.exception_clear();
                }
                if !HIT_POOL_UPCALL_FAILED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    log::warn!("hit sfx SoundPool upcall failed ({error}); mixing taps instead");
                }
                Ok(false)
            }
        }
    })
    .unwrap_or(false)
}

/// Queues one tap sound for the hit-sound thread without blocking the caller.
/// Returns false when the queue is unavailable or full — the caller then plays
/// through the mixer bank directly so a hit never goes silently missing.
pub fn queue_hit_via_pool(
    key: &str,
    gain: f32,
    fallback: Option<(Arc<rbaudio::Mixer>, Arc<rbaudio::Pcm>)>,
) -> bool {
    hit_queue()
        .try_send(HitPlayJob {
            key: key.to_owned(),
            gain,
            fallback,
        })
        .is_ok()
}

/// Judgement sound volumes in percent (0-100). `hit` drives the graded tap sounds,
/// `correct` the 正解音 JUST accent; zero mutes that layer entirely.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetHitSfxConfig<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    hit_volume: jint,
    correct_volume: jint,
) {
    let pct = |value: jint| (value.clamp(0, 100) as f32) / 100.0;
    shell::send(Command::SetSfxConfig(crate::session::SfxConfig {
        hit_gain: pct(hit_volume),
        correct_gain: pct(correct_volume),
    }));
}

/// Note size in renderer scale units (`1 + steps * 0.1`, MINI -3.. MAX +1 like the viewer).
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetObjectScale<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    scale: jfloat,
) {
    shell::send(Command::SetObjectScale(scale));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetCaptionLayout<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    scale: jfloat,
    position: jfloat,
) {
    shell::send(Command::SetCaptionLayout(scale, position));
}

/// Lane-guide beams announcing incoming objects at each judgement slot.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetLaneGuide<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    enabled: jboolean,
) {
    shell::send(Command::SetLaneGuide(enabled));
}

/// Judgement-area overlay: corner brackets marking where taps are judged (default off).
/// The procedural field furniture (lane dividers, border, entry lines) is always drawn.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetJudgeAreaOverlay<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    enabled: jboolean,
) {
    shell::send(Command::SetJudgeAreaOverlay(enabled));
}

/// Switch of the bigbang HUD shake (the arcade's customize page 4 option).
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetBigbangShake(
    _env: EnvUnowned<'_>,
    _this: JObject<'_>,
    enabled: jboolean,
) {
    shell::send(Command::SetBigbangShake(enabled));
}

/// Simultaneous-beam visibility and colour (RGB in 0-255). Hidden when `enabled` is false.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetBeam<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    enabled: jboolean,
    r: jint,
    g: jint,
    b: jint,
) {
    let color = [
        (r.clamp(0, 255) as f32) / 255.0,
        (g.clamp(0, 255) as f32) / 255.0,
        (b.clamp(0, 255) as f32) / 255.0,
    ];
    shell::send(Command::SetBeam { enabled, color });
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetHitStyles<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    alternate_lower: jboolean,
    alternate_upper: jboolean,
) {
    shell::send(Command::SetHitStyles([alternate_lower, alternate_upper]));
}

/// Selects a stage background package by index (gmbg_00..02); -1 = plain panel.
/// The client only offers indices whose animation is present on the device.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetBackgroundStyle<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    style: jint,
) {
    shell::send(Command::SetBackgroundStyle(style as u32));
}

/// Selects a stage frame package by index (gmframe_00..05); -1 = no frame overlay.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetFrameStyle<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    style: jint,
) {
    shell::send(Command::SetFrameStyle(style as u32));
}

/// Simultaneous-press ring style: flat gold ring or the classic radiance variant.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetMultiFxClassic<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    classic: jboolean,
) {
    shell::send(Command::SetMultiFxClassic(classic));
}

/// Applies the user's audio-offset calibration (milliseconds, positive = notes arrive later).
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetAudioOffset<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
    offset_ms: jint,
) {
    shell::send(Command::SetAudioOffsetMs(offset_ms));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativePause<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
) {
    shell::send(Command::Pause);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeResume<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
) {
    shell::send(Command::Resume);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeStop<'local>(
    _env: EnvUnowned<'local>,
    _this: JObject<'local>,
) {
    shell::send(Command::Stop);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeState<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> JString<'local> {
    let json = shell::state_json();
    rust_string(&mut env, &json, "nativeState")
}

/// Full-fidelity debug snapshot (session scene + renderer diagnostics) as JSON. Blocks up to
/// two seconds while the render thread answers; meant for the debug-mode dump button only.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeDebugJson<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> JString<'local> {
    let json = shell::debug_json();
    rust_string(&mut env, &json, "nativeDebugJson")
}

/// Installs the note/judgement skin from the APK assets (`assets/skin/`). Returns a JSON
/// status; a rejected skin keeps the geometric fallback.
#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeSetSkin<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    atlas_png: jni::objects::JByteArray<'local>,
    manifest_json: JString<'local>,
) -> JString<'local> {
    let Some(png) = java_bytes(&mut env, &atlas_png) else {
        return string_error(&mut env, "invalid atlas byte array");
    };
    let Some(manifest) = java_string(&mut env, &manifest_json) else {
        return string_error(&mut env, "invalid atlas manifest string");
    };
    let reply = match skin::decode_png_rgba(&png, manifest) {
        Ok(decoded) => {
            let skin::DecodedSkin {
                pixels,
                width,
                height,
                manifest_json,
            } = decoded;
            drop(pixels);
            let summary = serde_json::json!({
                "ok": true,
                "width": width,
                "height": height,
            });
            let source = skin::SkinSource {
                png,
                manifest_json,
                width,
                height,
            };
            if shell::send(Command::SetSkin(Box::new(source))) {
                summary
            } else {
                serde_json::json!({"ok": false, "error": "render thread unavailable"})
            }
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    };
    json_string(&mut env, &reply)
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeLoadAnimations<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    directory: JString<'local>,
) -> JString<'local> {
    let Some(directory) = java_string(&mut env, &directory) else {
        return string_error(&mut env, "invalid animation directory string");
    };
    let path = PathBuf::from(directory);
    let result = skin::load_animations(&path).and_then(|loaded| {
        let skin::LoadedAnimations {
            source,
            touch,
            pitch,
            result_layouts,
        } = loaded;
        let count = source.role_count();
        let cards = rbrender::animation::Role::MENU_MOVIES.map(|role| source.contains(role));
        let result_difficulty_light =
            source.contains(rbrender::animation::Role::ResultDifficultyLight);
        if !shell::send(Command::Animations(Arc::new(source))) {
            return Err("render thread unavailable".into());
        }
        Ok(serde_json::json!({"ok":true, "animation_scenes":count, "result_difficulty_light":result_difficulty_light, "card_select":cards[0], "card_movies":cards, "card_light":rbrender::animation::builtin_card_light().as_slice(),
            "card_touch":touch, "card_pitch":pitch, "result_layouts":result_layouts}))
    });
    let reply = match result {
        Ok(success) => success,
        Err(error) => serde_json::json!({"ok":false, "error":error}),
    };
    json_string(&mut env, &reply)
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_recollectbeat_player_RbPlayer_nativeTouch<'local>(
    env: EnvUnowned<'local>,
    _this: JObject<'local>,
    event: JObject<'local>,
) {
    if event.is_null() {
        return;
    }
    let decoded = std::panic::catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `event` is a live android.view.MotionEvent for the duration of this call.
        let raw =
            unsafe { AMotionEvent_fromJava(env.as_raw() as *mut _, event.as_raw() as *mut _) };
        // SAFETY: `AMotionEvent_fromJava` returns an owned copy (or null) that
        // `AInputEvent_release` must consume exactly once after decoding.
        let owned = unsafe { OwnedNativeEvent::new(raw, AInputEvent_release) };
        let Some(owned) = owned else {
            return Vec::new();
        };
        // SAFETY: `owned` keeps the native copy alive through decoding and releases it on drop,
        // including if decoding unwinds.
        let touches = unsafe { decode_motion_event(owned.as_ptr()) };
        drop(owned);
        touches
    }));
    let Ok(touches) = decoded else {
        log::error!("nativeTouch decode panicked; event dropped");
        return;
    };
    for touch in touches {
        shell::send(Command::Touch(touch));
    }
}
