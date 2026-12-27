# household: failure

- commit: 5be93e8518507f07fa526c0494c0b5435a5ace3b
- ref: main
- run: https://github.com/plentysoftware/plenty-wallet/actions/runs/52181120437
- time: 2026-12-27T23:12:27Z

## Errors
```
error: could not compile `cfg-if` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
note: If the build failed due to a missing target, you can run this command:
note: 
note:     rustup target install x86_64-linux-android
```
## End of the log
```
> Task :app:generateDebugRFile
> Task :app:mergeDebugAssets
> Task :shell:compileDebugKotlin NO-SOURCE

> Task :shell:compileDebugJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :app:compressDebugAssets
> Task :shell:bundleLibCompileToJarDebug
> Task :app:generateDebugGlobalSynthetics
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell:bundleLibRuntimeToDirDebug
> Task :shell:writeDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug

> Task :shell:processDebugManifest
/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:108:9-109:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:108 to replace other declarations but no other declaration present

> Task :app:mergeDebugResources

> Task :app:processDebugMainManifest
/home/runner/work/plenty-wallet/plenty-wallet/android/app/src/main/AndroidManifest.xml:19:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-wallet/plenty-wallet/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :shell:mapDebugSourceSetPaths
> Task :app:processDebugManifestForPackage
> Task :shell:compileDebugLibraryResources
> Task :app:mergeDebugJniLibFolders
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:processDebugResources
> Task :app:mergeDebugNativeLibs
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_wallet.so. Run with --info option to learn more.

> Task :app:mergeExtDexDebug
> Task :app:mergeLibDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_3-1798412796301.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-wallet/plenty-wallet/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 5m 31s
53 actionable tasks: 53 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
/tmp/tmp.0zJjBXvAXr/slint.tgz: OK
Slint patched for the private keyboard.
Slint a7e339888d0b4067f283789df3dc60b3f446e124 with the private keyboard, the swipe fix and the warm GL context is in /home/runner/work/plenty-wallet/plenty-wallet/.household/slint.
info: syncing channel updates for 1.101.0-x86_64-unknown-linux-gnu
info: latest update on 2026-12-24 for version 1.101.0 (4fe83d837 2026-12-22)
info: downloading 5 components
warn: the missing active toolchain `1.101.0-x86_64-unknown-linux-gnu` has been auto-installed
warn: this might cause rustup commands to take longer time to finish than expected
info: you may opt out with `RUSTUP_AUTO_INSTALL=0` or `rustup set auto-install disable`
warning: Environment variable `ANDROID_NDK_HOME = "/usr/local/lib/android/sdk/ndk/30.0.16248370"` doesn't match `ANDROID_NDK_ROOT = "/usr/local/lib/android/sdk/ndk/27.3.13750724"`
    Building x86_64 (x86_64-linux-android)
    Updating crates.io index
 Downloading crates ...
  Downloaded ecdsa v0.17.1
  Downloaded cipher v0.5.3
  Downloaded block-buffer v0.12.3
  Downloaded rfc6979 v0.6.0
  Downloaded serdect v0.4.3
  Downloaded signature v3.0.0
  Downloaded proc-macro-error3 v3.1.1
  Downloaded pem-rfc7468 v1.0.0
  Downloaded curve25519-dalek v5.1.0
  Downloaded proc-macro-error-attr3 v3.1.1
  Downloaded rusqlite v0.41.1
  Downloaded zip v9.10.0
  Downloaded libsqlite3-sys v0.39.1
   Compiling proc-macro2 v1.0.107
   Compiling unicode-ident v1.0.27
   Compiling quote v1.0.47
   Compiling libc v0.2.191
   Compiling cfg-if v1.0.5
error[E0463]: can't find crate for `core`
  |
  = note: the `x86_64-linux-android` target may not be installed
  = help: consider downloading the target with `rustup target add x86_64-linux-android`

For more information about this error, try `rustc --explain E0463`.
error: could not compile `cfg-if` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
note: If the build failed due to a missing target, you can run this command:
note: 
note:     rustup target install x86_64-linux-android
```
