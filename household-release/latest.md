# household-release: success

- commit: 5be93e8518507f07fa526c0494c0b5435a5ace3b
- ref: main
- run: https://github.com/plentysoftware/plenty-wallet/actions/runs/52186741826
- time: 2026-12-27T23:38:24Z

## Errors
```
```
## End of the log
```
> Task :shell:mergeReleaseGeneratedProguardFiles
> Task :shell:exportReleaseConsumerProguardFiles
> Task :app:processReleaseNavigationResources
> Task :app:parseReleaseLocalResources
> Task :app:generateReleaseRFile
> Task :shell:bundleLibCompileToJarRelease
> Task :app:javaPreCompileRelease
> Task :app:compileReleaseKotlin NO-SOURCE
> Task :app:compileReleaseJavaWithJavac
> Task :shell:prepareReleaseArtProfile
> Task :app:mergeReleaseArtProfile
> Task :shell:writeReleaseAarMetadata
> Task :app:mapReleaseSourceSetPaths
> Task :app:checkReleaseAarMetadata
> Task :app:compileReleaseNavigationResources
> Task :app:createReleaseCompatibleScreenManifests
> Task :app:extractDeepLinksRelease
> Task :shell:extractDeepLinksRelease

> Task :shell:processReleaseManifest
/home/runner/work/plenty-wallet/plenty-wallet/.household/plenty-connect/app/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:139:9-140:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:139 to replace other declarations but no other declaration present

> Task :app:mergeReleaseResources

> Task :app:processReleaseMainManifest
/home/runner/work/plenty-wallet/plenty-wallet/.household/plenty-connect/app/android/app/src/main/AndroidManifest.xml:7:86-119 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processReleaseManifest
> Task :shell:mapReleaseSourceSetPaths
> Task :app:processReleaseManifestForPackage
> Task :shell:compileReleaseLibraryResources
> Task :shell:bundleLibRuntimeToJarRelease
> Task :app:extractProguardFiles
> Task :app:compressReleaseJavaRes NO-SOURCE
> Task :shell:compressReleaseJavaRes NO-SOURCE
> Task :app:mergeReleaseJavaResource
> Task :app:mergeReleaseStartupProfile
> Task :app:generateReleaseAssets UP-TO-DATE
> Task :shell:generateReleaseAssets UP-TO-DATE
> Task :shell:mergeReleaseAssets
> Task :app:mergeReleaseAssets
> Task :app:compressReleaseAssets
> Task :app:processReleaseResources
> Task :app:extractReleaseVersionControlInfo
> Task :app:mergeReleaseGeneratedProguardFiles
> Task :shell:createFullJarRelease
> Task :shell:extractProguardFiles
> Task :app:expandReleaseArtProfileWildcards
> Task :shell:generateReleaseLintModel
> Task :shell:prepareLintJarForPublish
> Task :app:generateReleaseLintVitalReportModel
> Task :shell:checkReleaseAarMetadata
> Task :shell:extractDeepLinksForAarRelease
> Task :shell:extractReleaseAnnotations
> Task :shell:mergeReleaseConsumerProguardFiles
> Task :shell:mergeReleaseJavaResource
> Task :shell:syncReleaseLibJars
> Task :shell:bundleReleaseLocalLintAar
> Task :shell:lintVitalAnalyzeRelease
> Task :shell:writeReleaseLintModelMetadata
> Task :app:lintVitalAnalyzeRelease
> Task :shell:generateReleaseLintVitalModel
> Task :app:lintVitalReportRelease
> Task :app:lintVitalRelease
> Task :app:collectReleaseDependencies
> Task :app:sdkReleaseDependencyData
> Task :app:writeReleaseAppMetadata
> Task :app:writeReleaseSigningConfigVersions
> Task :shell:stripReleaseDebugSymbols NO-SOURCE
> Task :shell:copyReleaseJniLibsProjectAndLocalJars
> Task :shell:bundleReleaseAar
> Task :shell:mergeReleaseResources
> Task :shell:verifyReleaseResources
> Task :shell:assembleRelease
> Task :app:minifyReleaseWithR8
> Task :app:convertShrunkResourcesToBinaryRelease
> Task :app:optimizeReleaseResources
> Task :app:compileReleaseArtProfile

> Task :app:packageRelease
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:createReleaseApkListingFileRedirect
> Task :app:assembleRelease
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1798414045995.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-wallet/plenty-wallet/.household/plenty-connect/app/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 56s
83 actionable tasks: 83 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
- screenshots allowed in org.plentysoftware.wallet before its first start (su)
Screen: normal, 1080x2400, text 1x (set up by the workflow)

## Plenty Connect app first

- screenshots allowed in org.plentysoftware.connect before its first start (su)

## light

- Settings > Plenty Connect: opened a new screen
- Settings > Plenty Connect > Join Plenty Connect: opened a new screen
- Settings > Plenty Connect > Join Plenty Connect > Yes, use Plenty Connect: opened a new screen

## Scenarios (checked on the server)

- first install, after the Plenty Connect app: {"devices": [["s1:65Xvx6Sguu834H2VL65SHBnp7PgZhM1d6iyHlhW-K7qSG0a6rw", "dev_wSdx61nx.", "removed", null], ["s1:_lUdyFCqJ0khAsf3BepVzz54II9RW-Ra218dCunul9ltpIH-6gg", "dev_DjVQNzYn.", "on", null], ["s1:3kCHi4y6bEN2yPyc3YN3UV7grHZQIJPXUjw3W-wg97J0ZEYjg18ArZ-thdLxhvHppm0fPsI4", "dev_FD6pOnZh.", "on", null]], "records": {"wallet": {"dev_DjVQNzYn.": 1, "dev_FD6pOnZh.": 1}}}
- screenshots allowed in org.plentysoftware.wallet before its first start (su)
- uninstalled and installed again: {"devices": [["s1:65Xvx6Sguu834H2VL65SHBnp7PgZhM1d6iyHlhW-K7qSG0a6rw", "dev_wSdx61nx.", "removed", null], ["s1:_lUdyFCqJ0khAsf3BepVzz54II9RW-Ra218dCunul9ltpIH-6gg", "dev_DjVQNzYn.", "on", null], ["s1:3kCHi4y6bEN2yPyc3YN3UV7grHZQIJPXUjw3W-wg97J0ZEYjg18ArZ-thdLxhvHppm0fPsI4", "dev_FD6pOnZh.", "on", null]], "records": {"wallet": {"dev_DjVQNzYn.": 1, "dev_FD6pOnZh.": 1}}}
3 problems
```
