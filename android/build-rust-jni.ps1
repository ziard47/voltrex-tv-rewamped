$ErrorActionPreference = "Stop"
if (-not $env:ANDROID_NDK_HOME) {
    $env:ANDROID_NDK_HOME = "$env:LOCALAPPDATA\Android\Sdk\ndk\28.2.13676358"
}
Push-Location (Join-Path $PSScriptRoot "..")
try {
    cargo ndk -t arm64-v8a -t armeabi-v7a -o android/app/src/main/jniLibs build --release -p voltrex-android-jni
    Write-Output "Built libvoltrex_android.so for arm64-v8a and armeabi-v7a."
} finally {
    Pop-Location
}
