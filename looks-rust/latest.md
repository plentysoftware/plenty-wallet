# looks-rust: success

- commit: 9f07ede7a58279805e3ca7c085a79b832ee9a521
- ref: rust
- run: https://github.com/plentysoftware/plenty-wallet/actions/runs/49933003881
- time: 2026-12-17T00:08:10Z

## Errors
```
```
## End of the log
```
   Compiling qrcode v0.15.0
   Compiling jiff-tzdb v0.1.10
   Compiling jiff v0.2.46
   Compiling plenty-ui v0.15.0 (/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-ui)
   Compiling rxing v0.9.4
   Compiling rusqlite v0.37.0
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling plenty-sync v0.15.0 (/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-sync)
   Compiling slint-build v1.20.0 (/home/runner/work/_temp/slint/api/rs/build)
   Compiling plenty-shell v0.15.0 (/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-shell)
   Compiling wallet v0.21.0 (/home/runner/work/plenty-wallet/plenty-wallet/crates/wallet)
   Compiling plenty-wallet v0.21.0 (/home/runner/work/plenty-wallet/plenty-wallet/crates/app)
   Compiling plenty-store v0.15.0 (/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-store)
   Compiling plenty-backup v0.15.0 (/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-backup)
   Compiling slint-macros v1.20.0 (/home/runner/work/_temp/slint/api/rs/macros)
   Compiling wallet-logic v0.21.0 (/home/runner/work/plenty-wallet/plenty-wallet/crates/logic)
   Compiling slint v1.20.0 (/home/runner/work/_temp/slint/api/rs/slint)
    Finished `release` profile [optimized] target(s) in 4m 08s
     Copying libraries to /home/runner/work/plenty-wallet/plenty-wallet/crates/app/jniLibs

> Task :app:preBuild
> Task :app:preDebugBuild
> Task :app:mergeDebugNativeDebugMetadata NO-SOURCE
> Task :app:generateDebugResources
> Task :app:packageDebugResources
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preDebugBuild UP-TO-DATE
> Task :shell:processDebugNavigationResources
> Task :app:processDebugNavigationResources
> Task :shell:generateDebugResources
> Task :shell:packageDebugResources
> Task :app:javaPreCompileDebug
> Task :app:generateDebugAssets UP-TO-DATE
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :shell:javaPreCompileDebug
> Task :shell:parseDebugLocalResources
> Task :app:parseDebugLocalResources
> Task :shell:mergeDebugAssets
> Task :shell:generateDebugRFile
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
> Task :app:checkDebugDuplicateClasses
> Task :app:desugarDebugFileDependencies
> Task :shell:writeDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :shell:bundleLibRuntimeToDirDebug
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeLibDexDebug
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:79:9-80:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:79 to replace other declarations but no other declaration present

> Task :app:mergeDebugResources
> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-wallet/plenty-wallet/android/app/src/main/AndroidManifest.xml:19:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-wallet/plenty-wallet/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:mergeExtDexDebug
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:processDebugManifestForPackage
> Task :app:mergeDebugNativeLibs

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_wallet.so. Run with --info option to learn more.

> Task :app:processDebugResources
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1797464142691.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-wallet/plenty-wallet/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 5m 55s
53 actionable tasks: 53 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
/tmp/tmp.9EVEtPTFm2: 1 file pushed, 0 skipped. 1.8 MB/s (189 bytes in 0.000s)
screenshots allowed
problems: 9
```
