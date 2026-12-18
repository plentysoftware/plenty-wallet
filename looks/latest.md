# looks: success

- commit: a234729c99723a8a02a292743ad95f868aa18e53
- ref: main
- run: https://github.com/plentysoftware/plenty-wallet/actions/runs/50406541748
- time: 2026-12-18T23:41:56Z

## Errors
```
```
## End of the log
```
   Compiling plenty-wallet v0.22.0 (/home/runner/work/plenty-wallet/plenty-wallet/crates/app)
   Compiling wallet v0.22.0 (/home/runner/work/plenty-wallet/plenty-wallet/crates/wallet)
   Compiling slint-macros v1.20.0 (/home/runner/work/plenty-wallet/slint/api/rs/macros)
   Compiling slint v1.20.0 (/home/runner/work/plenty-wallet/slint/api/rs/slint)
   Compiling wallet-logic v0.22.0 (/home/runner/work/plenty-wallet/plenty-wallet/crates/logic)
   Compiling plenty-codes v0.33.0 (/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-codes)
warning: plenty-wallet@0.22.0: The property 'rotation-angle' has been deprecated: Please use 'transform-rotation' instead
warning: plenty-wallet@0.22.0:     --> /home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-ui/ui/plenty.slint:6304:175
warning: plenty-wallet@0.22.0:      |
warning: plenty-wallet@0.22.0: 6304 | ...px; height: 16px; y: (parent.height - self.height) / 2; rotation-angle: 90deg; accessible-role: none; }
warning: plenty-wallet@0.22.0:      |                                                            ^^^^^^^^^^^^^^
warning: plenty-wallet@0.22.0:      |
warning: plenty-wallet@0.22.0: The property 'viewport-height' has been deprecated: Please use 'content-height' instead
warning: plenty-wallet@0.22.0:     --> /home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-ui/ui/plenty.slint:6377:13
warning: plenty-wallet@0.22.0:      |
warning: plenty-wallet@0.22.0: 6377 |             viewport-height: rows.preferred-height;
warning: plenty-wallet@0.22.0:      |             ^^^^^^^^^^^^^^^
    Finished `release` profile [optimized] target(s) in 4m 21s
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
> Task :shell:javaPreCompileDebug
> Task :app:generateDebugAssets UP-TO-DATE
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :app:javaPreCompileDebug
> Task :shell:parseDebugLocalResources
> Task :shell:mergeDebugAssets
> Task :app:parseDebugLocalResources
> Task :app:generateDebugRFile
> Task :shell:generateDebugRFile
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
> Task :shell:writeDebugAarMetadata
> Task :shell:bundleLibRuntimeToDirDebug
> Task :app:mapDebugSourceSetPaths
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:108:9-109:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:108 to replace other declarations but no other declaration present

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
> Task :app:processDebugManifestForPackage
> Task :app:mergeLibDexDebug
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:processDebugResources
> Task :app:mergeDebugNativeLibs
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_wallet.so. Run with --info option to learn more.

> Task :app:mergeExtDexDebug
> Task :app:packageDebug
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :app:checkDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1797635391369.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-wallet/plenty-wallet/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 5m 59s
53 actionable tasks: 53 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
/tmp/tmp.tGhYWbpQLc: 1 file pushed, 0 skipped. 2.5 MB/s (189 bytes in 0.000s)
screenshots allowed
problems: 11
```
