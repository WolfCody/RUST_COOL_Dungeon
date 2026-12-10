//! Optional API 26+ Android audio backend. The main gameplay JNI library
//! deliberately has no AAudio dependency so the app can still start on API 21–25.

#[cfg(target_os = "android")]
mod audio_engine;
