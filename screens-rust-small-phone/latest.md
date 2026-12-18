# screens-rust-small-phone: success

- commit: 5fade9d99bc57599c740e2060c53495454e4c9d4
- ref: rust
- run: https://github.com/plentysoftware/plenty-wallet/actions/runs/50244629679
- time: 2026-12-18T07:52:00Z

## Errors
```
```
## End of the log
```
warning: plenty-wallet@0.22.0: 5971 |             viewport-height: rows.preferred-height;
warning: plenty-wallet@0.22.0:      |             ^^^^^^^^^^^^^^^
    Finished `release` profile [optimized] target(s) in 3m 03s
     Copying libraries to /home/runner/work/plenty-wallet/plenty-wallet/crates/app/jniLibs
To honour the JVM settings for this build a single-use Daemon process will be forked. For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/gradle_daemon.html#sec:disabling_the_daemon in the Gradle documentation.
Daemon will be stopped at the end of the build 
> Task :app:preBuild UP-TO-DATE
> Task :app:preDebugBuild UP-TO-DATE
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
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell:bundleLibRuntimeToDirDebug
> Task :app:mapDebugSourceSetPaths
> Task :shell:writeDebugAarMetadata
> Task :app:checkDebugAarMetadata
> Task :app:compileDebugNavigationResources
> Task :app:mergeLibDexDebug
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-wallet/plenty-wallet/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:95:9-96:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:95 to replace other declarations but no other declaration present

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
> Task :app:processDebugManifestForPackage
> Task :app:mergeDebugNativeLibs
> Task :app:mergeExtDexDebug
> Task :app:processDebugResources
> Task :app:validateSigningDebug
> Task :app:dexBuilderDebug
> Task :app:mergeProjectDexDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_wallet.so. Run with --info option to learn more.

> Task :shell:checkDebugAarMetadata
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :shell:copyDebugJniLibsProjectAndLocalJars

> Task :app:packageDebug
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :shell:extractDebugAnnotations
> Task :shell:extractDeepLinksForAarDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :shell:mergeDebugConsumerProguardFiles
> Task :shell:prepareDebugArtProfile
> Task :shell:prepareLintJarForPublish
> Task :shell:mergeDebugJavaResource
> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1797577521722.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-wallet/plenty-wallet/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 1m 22s
63 actionable tasks: 63 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
109 screenshots, 0 problems: out/report.md
```
