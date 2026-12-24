# Orca Mobile (dev.orca.app 0.0.78) - Android surface inventory

Evidence tags: **[APK]** read from the APK, **[SRC path:line]** read from source, **[INF]** inferred.

- APK: `app-release.apk`, from the official release, 133,328,035 bytes, sha256 `a5f8ed34...f400c`, matches the `.sha256` file. versionCode 42, versionName 0.0.78, AGP 9.2.1 (`app-metadata.properties`). Universal APK: arm64-v8a, armeabi-v7a, x86, x86_64 (same 31 libs each). One `classes.dex` (9.9 MB, R8-minified), `assets/index.android.bundle` (11.7 MB Hermes bytecode, version 99), `assets/app.config`, 3 ML Kit barcode `.tflite` models.
- Source ref used: tag `android-v0.0.78` = commit `ed1dbb251852c5893f9e76b671e03e058b742653` (2026-12-13). All files fetched individually by blob SHA from that tree. I did not read `main`. Paths below are relative to `mobile/`.
- Tools: `apkanalyzer` (already installed) for the manifest and dex class list. I wrote my own ELF64 parser (dynamic section, `.gnu.version_r`/`versym`, GNU/SysV hash for symbol count) and my own DEX method_ids reader. The APK was only unzipped and parsed; nothing from it was executed.
- `mobile/` has no `android/` directory (Expo prebuild). `MainApplication` and `MainActivity` were therefore read from the APK dex, not from source.

---------------------------------------------------------------------

## 1. Native libraries (arm64-v8a) [APK]

31 libs, 29,381,344 bytes. All `EM_AARCH64`, all PT_LOAD align 0x4000 (16 KB), none have `.symtab` (section headers present, symbols stripped); symbol versioning (`.gnu.version_r`) present on all.
Relocations (DT_RELA + DT_JMPREL, whole set): RELATIVE 38,366; ABS64 27,842; JUMP_SLOT 8,463; GLOB_DAT 5,143. Zero TLS relocations, zero TLSDESC, zero IRELATIVE, no DT_RELR, **no PT_TLS segment in any lib**. 26 libs have DT_INIT_ARRAY.

`sys` = NEEDED libs not in the APK (libc/libm/libdl omitted, every lib needs them). `app` = NEEDED libs inside the APK.

| lib | size | sys (besides c/m/dl) | app NEEDED |
|---|---:|---|---|
| libappmodules | 1,834,184 | - | react_codegen_{rngesturehandler_codegen,safeareacontext,rnscreens,rnsvg}, fbjni, jsi, reactnative, c++_shared |
| libbarhopper_v3 (ML Kit barcode) | 4,946,720 | jnigraphics, log | - |
| libc++_shared | 1,292,904 | - | - |
| libdatastore_shared_counter | 7,112 | - | - |
| libexpo-modules-core | 1,589,544 | log, android | expo-modules-jsi, jsi, fbjni, reactnative, c++_shared |
| libexpo-modules-jsi | 91,072 | - | jsi, fbjni, reactnative, c++_shared |
| libexpo-modules-v2 | 351,880 | log | jsi, c++_shared |
| libexpo-modules-worklets | 115,912 | log, android | expo-modules-jsi, expo-modules-core, worklets, jsi, fbjni, reactnative, c++_shared |
| libfbjni | 177,000 | android, log | c++_shared |
| libgesturehandler | 90,488 | - | reactnative, jsi, fbjni, worklets, c++_shared |
| libgifimage (Fresco) | 319,088 | jnigraphics, log, android | - |
| libhermestooling | 140,792 | android, log | reactnative, jsi, hermesvm, fbjni, c++_shared |
| libhermesvm | 2,705,536 | log | jsi, fbjni, c++_shared |
| libimage_processing_util_jni (CameraX) | 32,528 | log, android, jnigraphics | - |
| libimagepipeline (Fresco) | 8,760 | log, jnigraphics | - |
| libjsi | 412,784 | - | c++_shared |
| liblibsodium (JNI wrapper) | 248,272 | - | sodium, c++_shared |
| libnative-filters (Fresco) | 277,744 | log, jnigraphics | - |
| libnative-imagetranscoder (Fresco) | 585,376 | log | - |
| libreact_codegen_rngesturehandler_codegen | 365,984 | - | fbjni, jsi, reactnative, c++_shared |
| libreact_codegen_rnscreens | 1,230,296 | - | reactnative, jsi, fbjni, c++_shared |
| libreact_codegen_rnsvg | 771,800 | - | reactnative, jsi, fbjni, c++_shared |
| libreact_codegen_safeareacontext | 156,440 | - | fbjni, jsi, reactnative, c++_shared |
| libreactnative (merged RN) | 7,048,592 | android, log | fbjni, jsi, c++_shared |
| libreanimated | 1,666,760 | log, android | reactnative, jsi, fbjni, worklets, c++_shared |
| librnscreens | 103,928 | android | reactnative, jsi, fbjni, c++_shared |
| libsodium | 277,968 | - | - |
| libstatic-webp (Fresco) | 502,112 | log, jnigraphics, **z** | - |
| libsurface_util_jni (CameraX) | 4,896 | android | - |
| libworklets | 1,293,000 | android, log | reactnative, jsi, fbjni, hermesvm, c++_shared |
| libzstd-kmp (com.squareup.zstd) | 731,872 | - | - |

Union of NEEDED libs the runtime must provide (7):

| system lib | needed by (count) |
|---|---|
| libc.so | 31 (all) |
| libm.so | 30 (all except libsodium) |
| libdl.so | 31 (all) |
| liblog.so | 16: barhopper_v3, expo-modules-{core,v2,worklets}, fbjni, gifimage, hermestooling, hermesvm, image_processing_util_jni, imagepipeline, native-filters, native-imagetranscoder, reactnative, reanimated, static-webp, worklets |
| libandroid.so | 11: expo-modules-core, expo-modules-worklets, fbjni, gifimage, hermestooling, image_processing_util_jni, reactnative, reanimated, rnscreens, surface_util_jni, worklets |
| libjnigraphics.so | 6: barhopper_v3, gifimage, image_processing_util_jni, imagepipeline, native-filters, static-webp |
| libz.so | 1: static-webp |

**Absent from every DT_NEEDED**: libEGL, libGLESv2/3, libvulkan, libmediandk, libaaudio, libOpenSLES, libcamera2ndk, libnativewindow, libbinder_ndk, libcutils, libneuralnetworks. I also searched all 31 libs for those names as strings: only `libcutils.so` and `libneuralnetworks.so` appear (see section 2, dlopen).

## 2. Imported symbols (undefined dynamic symbols) [APK]

Method. Every lib has `.gnu.version_r`, so libc/libm/libdl symbols are attributed **exactly** by their version-needed file. liblog/libandroid/libjnigraphics/libz carry no version info, so those were attributed **by name prefix** (best effort) after removing every symbol that some other APK lib defines. After that filter only 37 unversioned symbols remain undefined; the other 2,996 unversioned undefined entries are intra-APK (JSI, fbjni, libc++, Hermes, sodium).

| system lib | distinct symbols imported | method |
|---|---:|---|
| libc.so | 259 (LIBC; 2 of them, `__write_chk` and `__fwrite_chk`, are version LIBC_N) | exact (verneed) |
| libm.so | 56 | exact |
| libdl.so | 6 | exact |
| libandroid.so | 16 | by prefix |
| liblog.so | 4 | by prefix |
| libjnigraphics.so | 3 | by prefix |
| libz.so | **0** (NEEDED by static-webp, nothing imported) | by prefix |
| libEGL / libGLES* / libmediandk / libaaudio / libOpenSLES / libvulkan | 0 | - |

Several libs list libandroid/liblog in NEEDED but import nothing from them (e.g. fbjni, hermestooling, rnscreens, gifimage for libandroid). [INF] linker flags rather than real use; the library only has to exist.

**libandroid.so full set (16)**
| symbol | imported by |
|---|---|
| AAssetManager_fromJava, AAssetManager_open, AAsset_close, AAsset_getBuffer, AAsset_getLength, AAsset_read | libreactnative |
| ANativeWindow_fromSurface | image_processing_util_jni, surface_util_jni |
| ANativeWindow_release | image_processing_util_jni, surface_util_jni |
| ANativeWindow_getFormat, _getHeight, _getWidth | surface_util_jni |
| ANativeWindow_lock, _setBuffersGeometry, _unlockAndPost | image_processing_util_jni |
| ATrace_beginSection, ATrace_endSection | libworklets |

**libjnigraphics.so full set (3)**: `AndroidBitmap_getInfo` (barhopper_v3, gifimage, native-filters, static-webp), `AndroidBitmap_lockPixels` and `AndroidBitmap_unlockPixels` (those four plus image_processing_util_jni, imagepipeline).

**liblog.so full set (4)**: `__android_log_print` (12 libs), `__android_log_write` (barhopper_v3, fbjni, reactnative, worklets), `__android_log_vprint` (barhopper_v3, hermesvm, reactnative), `__android_log_assert` (fbjni, hermestooling, reactnative).

**EGL/GLES/mediandk/aaudio/OpenSLES**: no static imports, no strings. (CameraX's `image_processing_util_jni`/`surface_util_jni` only use ANativeWindow, not EGL.) Framework-side GL in the dex is separate, see section 8.

**libdl.so (6)**: `dlopen`, `dlsym` (only barhopper_v3), `dlclose`, `dlerror`, `dladdr` (only fbjni), `dl_iterate_phdr` (26 libs).

**Optional/unresolved-by-design symbols (weak undefined, bind=WEAK, no provider in APK or bionic API level needed)**
| symbol | lib |
|---|---|
| `__cxa_thread_atexit_impl` | libc++_shared |
| `__gcov_flush`, `__gcov_dump` | barhopper_v3 |
| `MallocExtension_Internal_MarkThreadBusy/Idle`, `OPENSSL_memory_alloc/free/get_size`, `absl::leak_check_internal::DoIgnoreLeak`, `base::HasDuplicateGlobalSymbolsInternal` | barhopper_v3 |
| `ZSTD_trace_{compress,decompress}_{begin,end}` | zstd-kmp |

**Unusual: dlopen at runtime.** `libbarhopper_v3.so` imports `dlopen`/`dlsym` and contains the strings `libneuralnetworks.so`, `libcutils.so`, ~50 `ANeuralNetworks*` names, `ASharedMemory_create`, `ashmem_create_region`, `ANeuralNetworksMemory_createFromAHardwareBuffer` [APK]. [INF] This is the TFLite NNAPI delegate probing; all of it is optional and only reached when the QR scanner is created. It also reads `/proc/cpuinfo` and `/sys/devices/system/cpu/*` (cpuinfo_max_freq, topology, possible/present, kernel_max).
Other fixed paths in libs: `/dev/urandom` (barhopper, hermesvm, reactnative, sodium also `/dev/random`), `/proc/self/smaps`, `/proc/self/statm` (hermesvm), `/proc/self/fd/{1,2}` (jsi, reactnative), `/proc/cpuinfo` (native-imagetranscoder), `/data/local/tmp` (libc++).

**libc/libm/libdl: Linux- and bionic-specific items that stand out** (importer counts from the 31-lib set)
| symbol | importers |
|---|---|
| `syscall` | 27 libs (call sites and syscall numbers **not analysed**) |
| `getauxval` | 27 |
| `__system_property_get` | 26 |
| `dl_iterate_phdr` | 26 |
| `__register_atfork` | 20 |
| `__sF` (bionic stdio table) | 26; `stderr` also in expo-modules-v2, hermesvm, jsi, reactnative |
| `android_set_abort_message` | 7: barhopper_v3, c++_shared, gifimage, native-filters, native-imagetranscoder, static-webp, zstd-kmp |
| `prctl` | barhopper_v3, fbjni, hermesvm |
| `mremap` | barhopper_v3 |
| `madvise` | barhopper_v3, hermesvm, sodium; `mlock`/`munlock`: sodium |
| `pthread_getattr_np` | hermesvm; `pthread_setname_np`: reactnative, worklets; `pthread_setschedparam`: reactnative; `pthread_getschedparam`: barhopper_v3; `pthread_kill`: hermesvm |
| `gettid` | hermesvm, reactnative |
| `sendfile`, `ioctl`, `statvfs`, `utimensat`, `fdopendir`, `realpath`, `pathconf` | c++_shared (libc++ filesystem) |
| `flock`, `memalign`, `getuid` | barhopper_v3 |
| `sem_init/sem_wait/sem_post`, `sigaction`, `_setjmp/_longjmp`, `getrusage`, `tzset` | hermesvm |
| `popen`/`pclose`, `uname`, `fcntl` | jsi, reactnative (+hermesvm for uname, sodium for fcntl) |
| `poll`, `raise` | sodium |

**Not imported by any of the 31 libs** (statically and as strings): `epoll_*`, `eventfd`, `timerfd_*`, `inotify_*`, `signalfd`, `memfd_create`, `process_vm_*`, a direct `futex`, `ASharedMemory_*` as an import (only a string in barhopper), `android_dlopen_ext`, `__system_property_*` other than `_get`, any `AAudio`/`OpenSLES`/`EGL`/`GLES` symbol.

**Raw `svc #0` scan** (`01 00 00 d4`, 4-byte aligned, all executable PT_LOAD segments, arm64): 16 raw hits, **all inside `.gcc_except_table`** (LSDA data, not code): libexpo-modules-core 2, libexpo-modules-v2 1, libexpo-modules-worklets 1, libreactnative 10, libreanimated 1, libworklets 1. The other 25 libs: 0. Context words around the hits are not instruction-shaped. Net: **no real `svc` instructions outside libc**. [INF] `syscall()` is therefore the only route to raw syscalls.

## 3. Manifest [APK, via apkanalyzer]

Package `dev.orca.app`; `minSdkVersion` 24; `targetSdkVersion` 36; compileSdk 37 (codename "17"); application class `dev.orca.app.MainApplication`; `allowBackup=false`; `usesCleartextTraffic=true`; `extractNativeLibs=false`; `appComponentFactory=androidx.core.app.CoreComponentFactory`; `enableOnBackInvokedCallback=false`; `localeConfig` set; `dataExtractionRules` set.

**uses-permission**: CAMERA, INTERNET, MODIFY_AUDIO_SETTINGS, RECORD_AUDIO, VIBRATE, ACCESS_WIFI_STATE, ACCESS_NETWORK_STATE, RECEIVE_BOOT_COMPLETED, POST_NOTIFICATIONS, WAKE_LOCK, `com.google.android.c2dm.permission.RECEIVE`, READ/WRITE_EXTERNAL_STORAGE (maxSdk 32), `dev.orca.app.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (own signature perm), `com.google.android.finsky.permission.BIND_GET_INSTALL_REFERRER_SERVICE`, 16 launcher-badge permissions (Samsung, HTC, Sony, Huawei, OPPO, Anddoes, Majeur, Everything.me, `READ_APP_BADGE`). Blocked at config level: SYSTEM_ALERT_WINDOW, USE_BIOMETRIC, USE_FINGERPRINT [APK `assets/app.config`].

**uses-feature**
| name | required |
|---|---|
| android.hardware.wifi | false |
| android.hardware.screen.portrait | false |

No `android.hardware.camera` or `.microphone` entry. [INF] Play would then imply camera as required unless overridden; not verified.

**uses-library** (all required=false): `androidx.camera.extensions.impl`, `androidx.window.extensions`, `androidx.window.sidecar`.

**`<queries>`**: VIEW https browsable, VIEW `*/*`, OPEN_DOCUMENT(_TREE), GET_CONTENT, IMAGE_CAPTURE, ACTION_VIDEO_CAPTURE, `org.chromium.intent.action.{PAY,IS_READY_TO_PAY,UPDATE_PAYMENT_DETAILS}`, CameraX `VENDOR_ACTION`, packages `com.android.vending`, `com.google.android.tts`, `com.google.android.aicore`.

**Components**
| kind | class | exported | filters / notes |
|---|---|---|---|
| activity | dev.orca.app.MainActivity | **true** | MAIN/LAUNCHER; VIEW + DEFAULT + BROWSABLE with schemes `orca` and `exp+orca-mobile` (no host/path). launchMode singleTask(2), screenOrientation fullUser(13), windowSoftInputMode adjustResize(0x10), configChanges 0x80003ff4 (locale, keyboard, keyboardHidden, navigation, orientation, screenLayout, uiMode, screenSize, smallestScreenSize, density, layoutDirection + high bit 0x80000000 not decoded) |
| activity | com.canhub.cropper.CropImageActivity | false | - |
| activity | expo.modules.imagepicker.ExpoCropImageActivity | false | - |
| activity | expo.modules.notifications.service.NotificationForwarderActivity | false | noHistory, excludeFromRecents, taskAffinity "" |
| activity | com.google.mlkit.vision.codescanner.internal.GmsBarcodeScanningDelegateActivity | false | portrait; needs Play Services |
| activity | com.google.mlkit.vision.documentscanner.internal.GmsDocumentScanningDelegateActivity | false | portrait |
| activity | com.google.android.gms.common.api.GoogleApiActivity | false | - |
| service | expo.modules.notifications.service.ExpoFirebaseMessagingService | false | `com.google.firebase.MESSAGING_EVENT` prio -1 |
| service | com.google.firebase.messaging.FirebaseMessagingService | false | MESSAGING_EVENT prio -500, directBootAware |
| service | com.google.firebase.components.ComponentDiscoveryService | false | registrars: FirebaseMessaging(+Ktx), FirebaseInstallations(+Ktx), FirebaseCommonKtx, datatransport.TransportRegistrar |
| service | com.google.mlkit.common.internal.MlKitComponentDiscoveryService | false | registrars: Barcode, VisionCommon, CommonComponent |
| service | com.google.android.gms.metadata.ModuleDependencies | false, disabled | `MODULE_DEPENDENCIES` filter |
| service | expo.modules.taskmanager.TaskJobService | false | BIND_JOB_SERVICE |
| service | androidx.camera.core.impl.MetadataHolderService | false, disabled | default config `Camera2Config$DefaultProvider` |
| service | com.google.android.datatransport...JobInfoSchedulerService, TransportBackendDiscovery | false | - |
| receiver | expo.modules.notifications.service.NotificationsService | false | NOTIFICATION_EVENT, BOOT_COMPLETED, REBOOT, QUICKBOOT_POWERON (x2), MY_PACKAGE_REPLACED |
| receiver | expo.modules.taskmanager.TaskBroadcastReceiver | false | INTENT_ACTION, BOOT_COMPLETED, MY_PACKAGE_REPLACED |
| receiver | com.google.firebase.iid.FirebaseInstanceIdReceiver | **true**, perm `c2dm.permission.SEND` | `c2dm.intent.RECEIVE` |
| receiver | androidx.profileinstaller.ProfileInstallReceiver | **true**, perm `android.permission.DUMP` | INSTALL_PROFILE, SKIP_FILE, SAVE_PROFILE, BENCHMARK_OPERATION |
| receiver | ...datatransport...AlarmManagerSchedulerBroadcastReceiver | false | - |
| provider (all exported=false) | RNCWebViewFileProvider (`.fileprovider`), FileSystemFileProvider, ClipboardFileProvider, ImagePickerFileProvider, CropFileProvider (`.cropper.fileprovider`) | false | grantUriPermissions |
| provider | com.google.mlkit.common.internal.MlKitInitProvider (initOrder 99), com.google.firebase.provider.FirebaseInitProvider (initOrder 100) | false | auto-init at process start |
| provider | androidx.startup.InitializationProvider | false | EmojiCompatInitializer, ProcessLifecycleInitializer, ProfileInstallerInitializer |

**meta-data naming Google/Firebase/Expo components**: `com.google.firebase.messaging.default_notification_icon`, `expo.modules.notifications.default_notification_icon`, `com.google.mlkit.vision.DEPENDENCIES=barcode_ui`, `com.google.android.gms.version`, Firebase `com.google.firebase.components:*Registrar` entries (above), `com.google.android.gms.cloudmessaging.FINISHED_AFTER_HANDLED`, `expo.modules.updates.ENABLED=false`, `expo.modules.updates.*` (inert), `com.facebook.soloader.enabled=true`, `org.unimodules.core.AppLoader#react-native-headless`, `expo.modules.taskManager.oneAppId`. `google_app_id` and `gcm_defaultSenderId` exist in `resources.arsc`, so FirebaseInitProvider will init.

## 4. WebView usage

Two distinct WebView hosts exist. Both use the system `android.webkit.WebView` (no bundled engine); the APK ships `androidx.webkit` 1.14.0 [APK META-INF].

### 4a. `orca-mobile-web-shell` (all host screens after pairing)
Source: `modules/orca-mobile-web-shell/android/src/main/java/expo/modules/orcamobilewebshell/` (abbrev. `shell/`). Used by `app/h/[hostId]/index.tsx:40`, `app/h/[hostId]/tasks.tsx:28` via `src/mobile-web-shell/MobileWebShellScreen.tsx:401`.

**Content: not bundled in the APK.** The page is a "generation" (index.html + manifest.json + `assets/<sha256>.<ext>`) downloaded **from the paired desktop over the RPC channel** (`src/transport/web-bundle/mobile-web-bundle-operations.ts:20-26`, `mobile-web-bundle-fetch.ts`), sha256-verified in TS, stored in `filesDir` (`OrcaMobileWebShellModule.kt:89-95`), and served to the WebView entirely from `shouldInterceptRequest` on a synthetic origin `https://<32-hex-of-sha256(sessionId)>.orca-mobile-web.invalid/` (`MobileWebShellOrigin.kt:7,17-26`; `MobileWebShellDocument.kt:112` `loadUrl("$origin/")`). No network is ever used by the shell. [APK dex contains `.orca-mobile-web.invalid`, `orcaBridge`.]

| API | where | use |
|---|---|---|
| `WebView` subclass `MobileWebShellSelectionView` | `MobileWebShellSelectionView.java:11-114` | overrides `onCreateInputConnection`, `onFocusChanged`, `startActionMode(Callback[,type])`; toggles `setLayerType(LAYER_TYPE_HARDWARE)` for selection magnifier |
| `WebSettings` (all setters) | `MobileWebShellDocument.kt:245-260` | `javaScriptEnabled=true`; `domStorageEnabled=false`, `databaseEnabled=false`, `allowFileAccess=false`, `allowFileAccessFromFileURLs=false`, `allowUniversalAccessFromFileURLs=false`, `allowContentAccess=false`, `javaScriptCanOpenWindowsAutomatically=false`, `setSupportMultipleWindows(false)`, `mixedContentMode=MIXED_CONTENT_NEVER_ALLOW`, `cacheMode=LOAD_NO_CACHE`, `blockNetworkLoads=true`, `mediaPlaybackRequiresUserGesture=true`, `setGeolocationEnabled(false)` |
| `WebSettings.getDefaultUserAgent(ctx)` | `MobileWebShellNetworkApiBlocker.kt:48` | regex `Chrome/(\d+)\.` fallback, floor 99 |
| `WebViewClient.shouldInterceptRequest(view, WebResourceRequest)` | `MobileWebShellDocument.kt:366-374` | **core mechanism**: never returns null; returns `WebResourceResponse(mime, charset, 200, "OK", headers, ByteArrayInputStream)` or a refusal response. Reads `request.url/method/requestHeaders/isForMainFrame` (`:325-353`) |
| `shouldOverrideUrlLoading(view, WebResourceRequest)` | `:376-397` | cancels everything; main-frame gestured foreign URLs offered to JS (`MobileWebShellNavigationPolicy.kt`) |
| `onPageStarted`, `onPageFinished`, `onReceivedError`, `onReceivedHttpError` | `:399-432` | load state machine; `clearHistory()` on finish |
| `onRenderProcessGone(view, RenderProcessGoneDetail)` | `:435-442` | returns true, destroys WebView, emits `rendererGone(background, detail.didCrash())` |
| `WebChromeClient.onCreateWindow` | `:263-270` | returns false (only override) |
| `setDownloadListener {}` | `:271` | no-op |
| `view.onResume()/onPause()/stopLoading()/destroy()/loadUrl()/clearHistory()/post{}` | `:79,111-112,216-236,292,414` | lifecycle |
| `ViewCompat.setOnApplyWindowInsetsListener(view)` + `WindowInsetsCompat` | `:273-275,455-463` | zeroes systemBars, displayCutout, ime insets before the WebView sees them |
| **androidx.webkit `WebViewCompat.addWebMessageListener(view, "orcaBridge", setOf(origin), listener)`** | `:135-140` | the JS<->native bridge. Requires `WebViewFeature.WEB_MESSAGE_LISTENER` (Chromium 83). Listener gets `WebMessageCompat` (string only), `isMainFrame`, `JavaScriptReplyProxy`. Native-to-page via `JavaScriptReplyProxy.postMessage(String)` (`:180,212`). Cap 640 KiB (`MobileWebShellBridge.kt:10`) |
| `WebViewCompat.removeWebMessageListener` | `:149` | - |
| **`WebViewCompat.addDocumentStartJavaScript(view, script, setOf("*"))`** -> `ScriptHandler` | `MobileWebShellNetworkApiBlocker.kt:76-84` | needs `DOCUMENT_START_SCRIPT` (Chromium 101). Script redefines `WebSocket`, `RTCPeerConnection`, `webkitRTCPeerConnection`, `mozRTCPeerConnection` to throwing stubs and `navigator.serviceWorker` to undefined (`:13-23`). Fallback `PAGE_SCRIPT` injects `<script src=/orca-network-api-blocker.js>` after the doctype (`:62-71`) |
| `WebViewFeature.isFeatureSupported(WEB_MESSAGE_LISTENER / DOCUMENT_START_SCRIPT)` | `:42,45`; `MobileWebShellDocument.kt:129` | capability gating; `UNAVAILABLE` fails the load with `isolation-unavailable` |
| `WebViewCompat.getCurrentWebViewPackage(ctx)` | `OrcaMobileWebShellModule.kt:98-105` | provider name/version for the error screen |
| `addJavascriptInterface` | **not used in the shell** | grep over `mobile/` found it only in third-party RN WebView |
| `evaluateJavascript` | **not used in the shell** | the shell never evaluates JS; all traffic is the message listener |
| `WebMessagePort` / `postWebMessage` | **not used**; `WebMessageCompat` + `JavaScriptReplyProxy` instead | - |
| `WebViewAssetLoader` | **not used** (custom `shouldInterceptRequest` instead) | grep: no hits |
| `CookieManager`, `setWebContentsDebuggingEnabled` | not used by Orca code | - |
| Custom schemes | none; scheme is `https` with reserved `.invalid` TLD | `MobileWebShellOrigin.kt:5,7` |

Header/CSP manipulation is done in the interceptor (`MobileWebShellResponseHeaders.kt:8-25`): every response gets `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, `Content-Length`; `/` gets the CSP below plus `Referrer-Policy: no-referrer`; the visual-frame path gets its own CSP; everything else `sandbox; default-src 'none'`.
CSP (`MobileWebShellCsp.kt:4-31`): `default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self'; media-src blob:; object-src 'none'; frame-src 'self'; child-src 'none'; worker-src 'none'; base-uri about:; form-action 'none'; frame-ancestors 'none'`.
Page features used inside the shell page (desktop-built, not in the APK): fetch to same origin, blob:/data: images, `<video>/<audio>` via blob:, sandboxed srcdoc iframes, `window.orcaBridge.postMessage` and `.onmessage`.
Spare pool (`MobileWebShellSparePool.kt`): pre-creates a WebView off-screen, reads `ActivityManager.getMyMemoryState`, `isLowRamDevice`, `MemoryInfo.totalMem` (`:156-165`), discards on `ComponentCallbacks2.onTrimMemory` (`OrcaMobileWebShellModule.kt:27-36`).
Other Android APIs in the module: `Intent.ACTION_VIEW` with FileProvider URI and `queryIntentActivities(MATCH_DEFAULT_ONLY)` (`OrcaMobileWebShellModule.kt:56,146`); `Intent.ACTION_SEND` + `createChooser` (`MobileWebShellImageActions.kt:17-23`); `MediaStore.Images.Media` insert into `Pictures/Orca` (`:26-50`).

### 4b. `react-native-webview` 14.0.1 (terminal) [SRC + APK dex]
`src/terminal/webview/TerminalWebView.tsx:116-149` (and a font preview in `src/terminal/preferences/settings/TerminalFontPreview.tsx`). Content is **inline HTML** built from bundled strings: `source={{html}}` (`native-terminal-html.ts:13-51`) -> RN WebView's `loadDataWithBaseURL(baseUrl "", html, "text/html", "UTF-8", null)` (third-party `RNCWebViewManagerImpl.kt:388-396`, read from `react-native-webview@v14.0.1`). Props: `originWhitelist ['*']`, `javaScriptEnabled`, `scrollEnabled=false`, `nestedScrollEnabled`, `scalesPageToFit=false`, `textZoom=100`; handlers `onLoadStart/onMessage/onError/onHttpError/onRenderProcessGone`.
Orca patch (`patches/react-native-webview@14.0.1.patch:5-16`): the message listener drops non-main-frame and non-string messages.
Bridge in the library (third-party `RNCWebView.java:251-271,445-446`): `WebViewCompat.addWebMessageListener("ReactNativeWebView", Set.of("*"))` when supported, else `addJavascriptInterface(RNCWebViewBridge, "ReactNativeWebView")` whose only method is `@JavascriptInterface public void postMessage(String)` - **void, fire-and-forget, no synchronous return value**. Host-to-page is `evaluateJavascript(script, null)` and `postMessage` command (`:281,298-299`).
Framework methods referenced by the APK dex for android.webkit (method_ids, library code included) [APK]:
- `WebView`: `<init>, addJavascriptInterface, canGoBack/Forward, clearCache, clearFormData, clearHistory, destroy, evaluateJavascript, getCurrentWebViewPackage, getProgress, getSettings, getTitle, getUrl, getWebViewClassLoader, goBack/Forward, loadDataWithBaseURL, loadUrl, onCreateInputConnection, onFocusChanged, onPause/onResume, onScrollChanged, onSizeChanged, onTouchEvent, postUrl, reload, removeJavascriptInterface, setBackgroundColor, setDownloadListener, setWebChromeClient, setWebViewClient, setWebContentsDebuggingEnabled, stopLoading`.
- `WebSettings`: `getDefaultUserAgent, getJavaScriptEnabled, getMediaPlaybackRequiresUserGesture` + setters AllowContentAccess, AllowFileAccess, AllowFileAccessFromFileURLs, AllowUniversalAccessFromFileURLs, BlockNetworkLoads, BuiltInZoomControls, CacheMode, DatabaseEnabled, DisplayZoomControls, DomStorageEnabled, ForceDark, GeolocationEnabled, JavaScriptCanOpenWindowsAutomatically, JavaScriptEnabled, LoadWithOverviewMode, MediaPlaybackRequiresUserGesture, MinimumFontSize, MixedContentMode, SaveFormData, SavePassword, SupportMultipleWindows, TextZoom, UseWideViewPort, UserAgentString.
- `WebViewClient`: `doUpdateVisitedHistory, onPageFinished, onPageStarted, onReceivedError, onReceivedHttpAuthRequest, onReceivedHttpError, onRenderProcessGone`; `WebChromeClient`: `onHideCustomView, onProgressChanged` (+ `FileChooserParams`, `PermissionRequest`, `GeolocationPermissions$Callback`, `CustomViewCallback`).
- Others: `CookieManager {flush,getCookie,getInstance,removeAllCookies,setAcceptThirdPartyCookies,setCookie}`, `MimeTypeMap`, `URLUtil.guessFileName`, `RenderProcessGoneDetail.didCrash`, `SslErrorHandler.cancel`, `HttpAuthHandler.proceed`, `WebResourceRequest {getMethod,getRequestHeaders,getUrl,hasGesture,isForMainFrame}`, `WebResourceResponse {<init>,getReasonPhrase,getStatusCode}`, `ValueCallback`.
`setWebContentsDebuggingEnabled(true)` only when `ReactBuildConfig.DEBUG` (third-party `RNCWebViewManagerImpl.kt:91-93`).

**xterm.js / WebGL**: xterm 6.1.0-beta.340 + `@xterm/addon-webgl` 0.20.0-beta.333 + unicode11 (`package.json` deps). In the Android RN WebView the WebGL renderer is **disabled**: `webgl: Platform.OS !== 'android'` (`TerminalWebView.tsx:32`) sets `window.__orcaTerminalWebgl=false`, consumed by `shouldSkipWebglRenderer` (`src/terminal/document/document-host-seams.ts:103-118`), which also skips WebGL for any Android UA containing `wv` or with `window.ReactNativeWebView`. Comment: "Android WebView's WebGL2 atlas clips glyph rows and inflates RSS". Result: xterm's **DOM renderer** (canvas 2D only for text measurement). The same skip applies inside the shell page (`terminal-web-document-mount.ts:82-84`). [INF] A runtime therefore does not need WebGL for the terminal, but needs a Chromium-class WebView.
**Unresolved discrepancy**: the Hermes bundle in the APK contains none of the strings I tried from the terminal page (`sel-menu-copy`, `__orcaTerminalWebgl`, `xterm`, `Terminal WebView load failed`), while strings from pairing, shell and notification code are present. Source at the tag imports `TerminalWebView` via `TerminalPaneView.tsx`. I could not determine why; do not assume the inline-HTML terminal path is exercised in this build.

## 5. Pairing and connectivity

Summary [SRC unless noted]: pairing offer = base64url(JSON) delivered as `orca://pair?code=<b64>` (or `#<b64>`). Entry paths: QR via camera, paste, external deep link. After pairing: direct WebSocket to desktop (`ws://`/`wss://`, E2EE with NaCl box/secretbox), or HTTPS-director + cell **relay** when the direct endpoint is unreachable. **No** mDNS/Bonjour/NsdManager, **no** WebRTC, **no** Tailscale integration (only a UI hint string).

| item | evidence |
|---|---|
| Offer schema: `v=2`, `endpoint`, `deviceToken`, `publicKeyB64` (Curve25519, pinned), optional `relay {directorUrl, cellUrl (https origins), relayHostId, inviteToken, inviteExpiresAt (<=10 min), e2eeFraming 2}`, `scope`, `hostDescriptor` | `src/shared/remote-runtime/pairing/mobile-relay-pairing-offer.ts:11-111` (repo-root `src/`, outside `mobile/`, same ref) |
| URL parsing `orca://pair?code=` / `#fragment`; paste accepts URL or raw base64 | `src/pairing/pairing.ts:23-53,55-71` |
| QR scan: `CameraView facing="back" barcodeScannerSettings={{barcodeTypes:['qr']}} onBarcodeScanned` from `expo-camera`, `useCameraPermissions` | `app/pair-scan.tsx:13,15,350-354` |
| **No-camera path**: "Paste code" in Home empty state hands code in memory to scan screen; it pairs without the camera (`app/pair-scan.tsx:11-12`; `src/home/MobileHomeEmptyState.tsx:50-63`); camera-denied screen also offers paste (`pair-scan.tsx:325-332`) | yes |
| Deep link: intent filter `orca`/`exp+orca-mobile` [APK]; `usePairingLinks` -> `/pair-confirm?code=` (`src/navigation/use-pairing-links.ts:20-24,51`); `app/pair.tsx:22-48` for `orca://pair` route. Always passes through the confirm screen (`src/pairing/pasted-pairing-code.ts:1`) | yes |
| Direct transport: `new WebSocket(endpoint)` (RN -> OkHttp) | `src/transport/rpc/rpc-client-socket-session.ts:60`; cleartext allowed (`usesCleartextTraffic` [APK]); manual endpoint edit accepts `ws://`, `wss://`, host:port (`src/transport/hosts/host-endpoint-copy.ts:8`) |
| Relay: WebSocket to director/cell via `createNativeRelayWebSocket` | `src/transport/encryption/mobile-relay-client-platform.ts:18-39`; `src/pairing/mobile-relay-invite-director.ts:31` |
| Encryption: tweetnacl box/secretbox in JS (`src/transport/encryption/e2ee.ts:2,18-76`); optional native libsodium JSI + `OrcaGzipUtf8Codec` offload | `paired-e2ee-native-bindings.ts:16-26` |
| Credential storage: `expo-secure-store` with `WHEN_UNLOCKED_THIS_DEVICE_ONLY`; "alias-local encryption faults" noted for Android | `src/host-credentials/pairing-keychain.ts:2,5-24` |
| Misc storage: `@react-native-async-storage/async-storage` | `src/bots/*-store.ts` |
| Connectivity signals: `expo-network` | `src/transport/connection/connectivity-handoff.ts`, `host-path-memory.ts:68` |
| Push: `Notifications.getDevicePushTokenAsync()` (raw FCM token) wrapped in try/catch returning null | `src/notifications/push-registration/push-token.ts:30-36` |
| Biometrics | **none**: no source hits for local-authentication/biometric; `USE_BIOMETRIC`/`USE_FINGERPRINT` blocked in config [APK]. (`androidx.biometric` 1.1.0 is on the classpath as a transitive library.) |
| mDNS/NSD/Bonjour/zeroconf, WebRTC, Tailscale APIs | grep over `app/ src/ index.js`: no hits (Tailscale: hint text only, `src/transport/connection/connection-health.ts:129-130`) |
| Update check | GitHub release API fetch (`src/app-update/github-release-update-source.ts:6`), iTunes lookup for iOS |

Android APIs on the pairing path: CameraX/Camera2 (via expo-camera) + ML Kit bundled barcode model (libbarhopper_v3, `assets/mlkit_barcode_models/*.tflite`) [APK; implementation of expo-camera itself not read, so this link is INF]; Android Keystore through expo-secure-store (dex references `KeyGenParameterSpec$Builder` 6 methods, `java.security.KeyStore` 7, `javax.crypto.Cipher` 7); `ConnectivityManager` (7 methods); `NotificationManager` (17); FCM via Play Services (Firebase init at process start).

## 6. Other native modules

| module | Android APIs | native libs | optional at startup? |
|---|---|---|---|
| `@orca/expo-two-way-audio` (`packages/expo-two-way-audio/android/.../twowayaudio/`) | `AudioRecord(VOICE_COMMUNICATION, 16 kHz, mono, PCM16)` + `getMinBufferSize` (`AudioEngine.kt:207-216`); `AcousticEchoCanceler`, `NoiseSuppressor` (`:220-229`); `AudioManager` mode `MODE_IN_COMMUNICATION`, `requestAudioFocus`/`AudioFocusRequest`, `getDevices`, `setCommunicationDevice` (`:72-129,149-198,324`); `AudioDeviceInfo`, `AudioAttributes`; `Permissions` manager for `RECORD_AUDIO` (`ExpoTwoWayAudioModule.kt:79-103`). On-device STT: ML Kit GenAI `SpeechRecognition` (SDK>=31, needs AICore) and `android.speech.SpeechRecognizer.createOnDeviceSpeechRecognizer` (SDK>=33), audio piped via `ParcelFileDescriptor` (`OnDeviceSpeech.kt:23-26`, `MlKitSpeechEngine.kt:61`, `PlatformSpeechEngine.kt:38,157`). **No `AudioTrack`, no AAudio/OpenSL** (dex has no `AudioTrack` reference). | none | Engine is created only on `initialize()` (`:28-40`, returns false on exception); called from the dictation flow `src/platform/audio-capture/native-audio-device.ts:33-44`. Nothing at startup touches it. The JS wrapper does `requireNativeModule('ExpoTwoWayAudio')` at import (`src/ExpoTwoWayAudioModule.ts:4`), which succeeds because the module is autolinked. [INF] First screen does not need it. |
| `orca-play-store-presence` (`OrcaPlayStorePresenceModule.kt:15-41`) | `PackageManager.getApplicationInfo("com.android.vending").enabled`; `getInstallSourceInfo(pkg).installingPackageName` (API 30+) else `getInstallerPackageName` | none | JS side is `requireOptionalNativeModule` and null-safe (`src/index.ts:11`); callers: `src/app-update/app-update-runtime.ts:29`, `src/app-move/app-move-gate.ts:19`. `isInstalledByPlayStore` runs at startup through `appUpdateChecker.start()` (`app/_layout.tsx:123`) [INF]; returns false when there is no Play Store. |
| libsodium (`react-native-libsodium` 1.7.0) | JSI install via `NativeModules.Libsodium.install()` | liblibsodium.so + libsodium.so | `loadPairedE2EENativeBindings` returns `null` when absent (`paired-e2ee-native-bindings.ts:16-26`); loaded from `index.js:10` as a provider. [INF] falls back to tweetnacl JS; pairing still works, slower. |
| `orca-gzip-utf8-codec` (`modules/orca-gzip-utf8-codec/android/.../`) | pure JVM: `java.util.zip.Inflater/CRC32`, `org.brotli.dec.BrotliInputStream`, `java.nio.charset` | none | **Not optional for the shell page bundle**: "Hermes has no brotli, so there is no JS fallback" (`paired-e2ee-native-codec.ts:14`). `loadPairedE2EENativeBindings` returns null if absent. |
| `orca-mobile-web-shell` | section 4a | none | Home screen is native RN (`app/index.tsx:1-3`); WebView is created only when a host route mounts (and for the spare pool after a host is open). First screen needs no WebView. |
| `expo-notifications` + `expo-task-manager` + Firebase | `NotificationManager` channels, `JobScheduler`/`TaskJobService`, `getDevicePushTokenAsync` (needs Play Services) | none | Calls at boot: `ensureDesktopNotificationChannel` (`app/_layout.tsx:69`), `registerPushDismissalTask` (`:74`), `startPushTokenSync` (`:121`), foreground push (`:124`); each `.catch(()=>{})` or try/catch. FirebaseInitProvider/MlKitInitProvider run before `Application.onCreate`. |
| `expo-camera` | CameraX, `libbarhopper_v3`, `libimage_processing_util_jni`, `libsurface_util_jni`; `camera-mlkit-vision` | 3 libs | Only on the pair-scan route; a permission request is made only there (`app/pair-scan.tsx:13`). |
| `expo-image-picker`, `expo-document-picker`, `expo-clipboard`, `expo-file-system`, `expo-haptics` (Vibrator/VibrationEffect), `expo-keep-awake` (used during dictation, `native-audio-device.ts`), `expo-crypto`, `expo-linking`, `expo-constants`, `expo-localization`, `expo-network`, `expo-secure-store` | standard framework services (ContentResolver, PackageManager, ClipboardManager, Vibrator, MessageDigest, ConnectivityManager, KeyStore) | none | on demand |

## 7. Startup path

**Versions** [SRC `package.json`; APK consistent]: React Native 0.88.1 (patched, `patches/react-native@0.88.1.patch`), React 19.3.0, Expo SDK 58 (`expo ~58.0.22`; `app.config` `sdkVersion 58.0.0` [APK]), Hermes with bytecode v99 [APK bundle header `c61fbc03c103191f`, version 99], reanimated 4.7.1, worklets 0.13.0, gesture-handler 3.x, screens 4.x, safe-area-context 5.x, svg 15.16, webview 14.0.1. `newArchEnabled: true` and `experiments.reactCompiler: true` [APK `assets/app.config`]. New Architecture [APK]: `libreact_codegen_*`, `libappmodules.so`, Fabric strings (`libfabricjni`, `libuimanagerjni`, `libturbomodulejsijni`) inside merged `libreactnative.so`.

**Expo modules in the build** (names from `Name()` strings in dex, cross-checked with `package.json`) [APK + SRC]: ExpoApplication, ExpoAsset, ExpoBadge, ExpoCamera, ExpoClipboard, ExpoCrypto(+AES), ExpoDevLauncher (expo-dev-client is in the **release** APK, `expo.modules.devlauncher`/`devmenu` packages present), ExpoDocumentPicker, ExpoDomWebView, ExpoFetch, ExpoFontLoader, ExpoHaptics, ExpoKeepAwake, ExpoLinking, ExpoLocalization, ExpoNetwork, ExpoNotifications (channels, scheduler, presenter, handler, push token manager, topic subscription), ExpoSecureStore, ExpoSplashScreen, ExpoTaskManager, ExponentConstants, ExponentFileSystem, ExponentImagePicker + ExpoCropImage, ExpoRouter (JS), plus ExpoTwoWayAudio, OrcaMobileWebShell, OrcaPlayStorePresence, OrcaGzipUtf8Codec. Non-Expo native: RN core, react-native-webview, async-storage, gesture-handler, reanimated, worklets, screens, svg, safe-area-context, libsodium, Fresco.

**`MainApplication.onCreate`** [APK dex, R8-obfuscated; semantics from the called framework/RN APIs]:
1. `super.onCreate()`
2. ReleaseLevel `"STABLE"` enum
3. `SoLoader.init(this, OpenSourceMergedSoMapping)` (merged-SO mapping, the `libreactnative.so`/`libappmodules.so` layout)
4. Three `ReactNativeFeatureFlagsCxxInterop.override(...)` calls (provider classes obfuscated, flag values not decoded) with one further obfuscated static call between them; [INF] the latter is the new-architecture entry point (`DefaultNewArchitectureEntryPoint.load`)
5. `WindowUtilKt.setEdgeToEdgeFeatureFlagOn()`
6. Expo `ApplicationLifecycleDispatcher.onApplicationCreate`: each `ApplicationLifecycleListener` from the package list
The constructor builds a Kotlin `lazy` (field `MainApplication.x`, accessor `a()`); [INF] it holds the `ReactHost`. `onConfigurationChanged` forwards to the same Expo listeners.
Before this, process start runs ContentProviders: `FirebaseInitProvider` (100), `MlKitInitProvider` (99), `androidx.startup.InitializationProvider` (EmojiCompat, ProcessLifecycle, ProfileInstaller).

**`MainActivity`** [APK dex; source plugins `plugins/android-window-density.js`, `android-navigation-bar-theme.js`, `android-respect-rotation-lock.js`]: extends ReactActivity (Expo `ReactActivityDelegateWrapper`). `onCreate`: branches on `SDK_INT >= 31` to one of two obfuscated splash installers ([INF] platform `android.window.SplashScreen` vs `androidx.core.splashscreen`, both present in the APK), registers a `ReactMarker` listener, adds an `OnPreDrawListener` on the content view, then calls `super.onCreate`. `onPostCreate`: `getWindow().getDecorView()` + preDraw listener that re-syncs `DisplayMetricsHolder` density (`plugins/android-window-density.js`). `onResume`/`onConfigurationChanged`: `useWindowDensity()`. A configuration listener sets `WindowInsetsControllerCompat.isAppearanceLightNavigationBars` from the night-mode bit. The back-handling method (`b()`) calls `moveTaskToBack(false)` when `SDK_INT <= 30`.

**JS entry** [SRC `index.js:1-10`]: `plural-rules-polyfill`, `push-background-dismissal` (defines a TaskManager task, `src/notifications/dismissal/push-background-dismissal.ts:9`), `providePairedE2EENativeBindings(loadPairedE2EENativeBindings)`, then `expo-router/entry`.
**Root layout** [SRC `app/_layout.tsx`]: `SplashScreen.preventAutoHideAsync()` (`:62`); `startMobileAppearance()` (`:64`) and `startMobileUiLanguage()` (`:66`) awaited before hide; `Notifications.setNotificationHandler` (`:77`); effects: `recoverMobileRelayPairing` (`:117`), `startPushTokenSync` (`:121`), `appUpdateChecker.start` (`:123`), `startAndroidForegroundPushPresentation` (`:124`), `startJsStallWatch` (`:125`). Splash hides after `Promise.all([appearanceReady, languageReady])` + one `requestAnimationFrame` (`:210-219`) from `onNavigatorLayout`. First route `app/index.tsx` = `MobileHomeScreen` (native RN, no WebView). **Firebase**: initialised by `FirebaseInitProvider`; JS only asks for a push token (null on failure).
Hermes: `libhermesvm.so` + `libhermestooling.so`; JS is precompiled bytecode v99 in `assets/index.android.bundle`.
Reanimated/worklets: native `libreanimated.so`, `libworklets.so` loaded by RN modules; they import `ATrace_*` and need `libhermesvm` (worklets NEEDED).

## 8. Framework surface referenced by the dex [APK, own DEX parser]

639 distinct `android.*` classes referenced from method_ids/field_ids (excludes classes defined in the dex), 4,649 members. Library code is included, so presence means "referenced", not "reached at startup".
By package: view 104 classes/1,076 members; graphics 89/631; content 53/406; os 46/297; widget 45/474; text 41/173; media 40/205; app 39/383; hardware 38/223; util 26/161; icu 25/120; webkit 18/105; net 13/67; animation 11/76; provider 11/32; database 9/52; opengl 5/68; renderscript 4/10; window 4/10; system 4/25; transition 3/15; security 2/8; speech 2/11; location 2/11; telephony, accounts, accessibilityservice, preference, service 1 each. Also `javax` 16, `org` 12 (json/w3c), `dalvik` 2, `sun` 1.
Heavy-hitters worth noting for a framework: `android.opengl.GLES20` (41 methods) and `EGL14` (16) [referenced by CameraX/expo-camera, not by Orca code]; `android.hardware.camera2.CameraManager` (9); `MediaCodec` (17); `ImageReader` (10); `SurfaceTexture` (8); `TextureView` (7); `AudioRecord` (13); `AudioManager` (15); `SpeechRecognizer` (8); `NotificationManager` (17); `JobScheduler` (3); `AlarmManager` (5); `PackageManager` (27); `ContentResolver` (15); `SQLiteDatabase` (14); `SensorManager` (6); `DisplayManager` (4); `WindowInsets` (29); `Choreographer` (3). Not referenced: `AudioTrack`, `MediaPlayer`, `MediaRecorder`, `NsdManager`, `WifiManager`, `BluetoothAdapter`, `FingerprintManager`, `TextToSpeech`.

## 9. What I could not determine

- Call-site arguments for `syscall()` (27 libs import it); no syscall numbers extracted.
- Whether the terminal inline-HTML path (section 4b) is actually in this build: the strings are absent from the Hermes bundle (section 4b discrepancy).
- Exact `ReactNativeFeatureFlags` overrides and the Expo `ReactActivityDelegateWrapper` behaviours: dex is obfuscated and I did not decompile past the framework/RN calls.
- Manifest `@ref/0x...` resources (themes, `fileprovider` paths XML, `locales_config`) are not resolved; the high bit `0x80000000` in `configChanges` is undecoded.
- Source of `expo-camera`, `expo-notifications`, `expo-secure-store`, `react-native-libsodium` Android code was not read; claims about their Android API use come from dex references and are INF.
- Whether `main` differs from `android-v0.0.78`; only the tag was read.
- Which Android code first loads `libzstd-kmp.so` (`com.squareup.zstd` present in dex) and `libdatastore_shared_counter.so`.
