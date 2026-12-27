# household: success

- commit: 5be93e8518507f07fa526c0494c0b5435a5ace3b
- ref: main
- run: https://github.com/plentysoftware/plenty-wallet/actions/runs/52186741826
- time: 2026-12-27T23:47:55Z

## Errors
```
```
## End of the log
```
> Task :app:compileDebugNavigationResources
> Task :app:mergeLibDexDebug
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-wallet/plenty-wallet/.household/plenty-connect/app/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:139:9-140:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:139 to replace other declarations but no other declaration present

> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-wallet/plenty-wallet/.household/plenty-connect/app/android/app/src/main/AndroidManifest.xml:7:86-119 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :app:processDebugManifestForPackage
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:mergeDebugNativeLibs

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_connect.so. Run with --info option to learn more.

> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :shell:checkDebugAarMetadata
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :shell:copyDebugJniLibsProjectAndLocalJars
> Task :app:processDebugResources
> Task :shell:extractDebugAnnotations
> Task :app:dexBuilderDebug
> Task :shell:extractDeepLinksForAarDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :shell:mergeDebugConsumerProguardFiles
> Task :shell:prepareDebugArtProfile
> Task :app:mergeProjectDexDebug
> Task :shell:prepareLintJarForPublish
> Task :shell:mergeDebugJavaResource
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug

> Task :app:packageDebug
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1798414397166.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-wallet/plenty-wallet/.household/plenty-connect/app/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 41s
63 actionable tasks: 63 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
- screenshots allowed in org.plentysoftware.wallet.debug before its first start (run-as)
Screen: normal, 1080x2400, text 1x (set up by the workflow)

## Plenty Connect app first

- screenshots allowed in org.plentysoftware.connect.debug before its first start (run-as)

## light

- Settings > Plenty Connect: opened a new screen
- Settings > Plenty Connect > Join Plenty Connect: opened a new screen
- Settings > Plenty Connect > Join Plenty Connect > Scan the QR code: opened a dialog
- Settings > Plenty Connect > Join Plenty Connect > Paste: changed something on the page
- Settings > Plenty Connect > Join Plenty Connect > Join: changed something on the page
- Settings > Other ways to sync: opened a new screen
- Settings > Other ways to sync > Sync with another device, Off: opened a new screen
- Settings > Other ways to sync > Sync with another device, Off > Pair a device: opened a new screen
- Settings > Other ways to sync > Sync through a folder, Off: opened a new screen
- Settings > Other ways to sync > Sync through a folder, Off > Choose folder, None: opened another app (com.google.android.documentsui)
- Settings > Other ways to sync > Sync through a folder, Off > Lock the sync files, With the backup password: changed something on the page
- Settings > Your data: opened a new screen
- Settings > Your data > Choose what to export: opened a new screen
- Settings > Your data > Choose what to export > Plenty Wallet backup: **nothing happened**
- Settings > Your data > Choose what to export > Catima: changed something on the page
- Settings > Your data > Choose what to export > Apple Wallet passes: changed something on the page
- Settings > Your data > Choose what to export > Spreadsheet: changed something on the page
- Settings > Your data > Choose what to export > Select all: changed something on the page
- Settings > Your data > Choose what to export > Select none: changed something on the page
- Settings > Your data > Choose what to export > Tick something to export: changed something on the page
- Settings > Your data > Choose what to import: opened another app (com.google.android.documentsui)
- Settings > Your data > Transfer between devices: opened a new screen
- Settings > Your data > Transfer between devices > Save to a folder: changed something on the page
- Settings > Your data > Other apps and files: opened a new screen
- Settings > Your data > Other apps and files > Plenty Wallet backup, In and out: opened another app (com.google.android.documentsui)
- Settings > Your data > Other apps and files > Catima, In and out: opened another app (com.google.android.documentsui)
- Settings > Your data > Other apps and files > FossWallet, In and out: opened another app (com.google.android.documentsui)
- Settings > Your data > Other apps and files > PassAndroid, In only: opened another app (com.google.android.documentsui)
- Settings > Your data > Other apps and files > Apple Wallet passes, In and out: opened another app (com.google.android.documentsui)
- Settings > Your data > Other apps and files > Spreadsheet, In and out: opened another app (com.google.android.documentsui)
- Settings > Your data > Other apps and files > PDF or picture, In only: changed something on the page
- Settings > Your data > What's stored: changed something on the page
- Settings > Backups: opened a new screen
- Settings > Backups > Backup folder, Not chosen: opened another app (com.google.android.documentsui)
- Settings > Backups > How often, Off: changed something on the page
- Settings > Backups > Keep, The newest 7: opened a new screen
- Settings > Backups > Keep, The newest 7 > The newest 2: opened a new screen

## Scenarios (checked on the server)

- first install, after the Plenty Connect app: {"devices": [["s1:C0lb-J25yUll6YXoflFUywx1BSPFfwjiFpH5qICw-E7xfrfkyQ", "dev_Ymwi6Cwm.", "removed", null], ["s1:cCS0MV4quowe5ebC4zI_AiQHssZzmFbaylcqsbZT4_ElQPztYVU", "dev_ZI2HGqWR.", "on", null]], "records": {"wallet": {"dev_Ymwi6Cwm.": 1, "dev_ZI2HGqWR.": 1}}}
3 problems
```
