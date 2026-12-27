# Household check: org.plentysoftware.wallet

## Problems

- The Plenty Connect app didn't join the test household
- Reinstall: the new install didn't get a device of its own (it would write over the old install's things)
- Leave and join again: the app wasn't joined to Plenty Connect after the reinstall (its Plenty Connect page offers to join)
- screenshots allowed in org.plentysoftware.wallet before its first start (su)

Screen: normal, 1080x2400, text 1x (set up by the workflow)


## Plenty Connect app first


- screenshots allowed in org.plentysoftware.connect before its first start (su)

![Plenty Connect app: didn't join](shots/001-plenty-connect-app-didn-t-join.png)  
Plenty Connect app: didn't join


## light


![light: main screen](shots/002-light-main-screen.png)  
light: main screen

![light: settings](shots/003-light-settings.png)  
light: settings

![Settings > Plenty Connect](shots/004-settings-plenty-connect.png)  
Settings > Plenty Connect

- Settings > Plenty Connect: opened a new screen

![Settings > Plenty Connect > Join Plenty Connect](shots/005-settings-plenty-connect-join-plenty-connect.png)  
Settings > Plenty Connect > Join Plenty Connect

- Settings > Plenty Connect > Join Plenty Connect: opened a new screen

![Settings > Plenty Connect > Join Plenty Connect > Yes, use Plenty Connect](shots/006-settings-plenty-connect-join-plenty-connect-yes-use-plenty-c.png)  
Settings > Plenty Connect > Join Plenty Connect > Yes, use Plenty Connect

- Settings > Plenty Connect > Join Plenty Connect > Yes, use Plenty Connect: opened a new screen


## Scenarios (checked on the server)


- first install, after the Plenty Connect app: {"devices": [["s1:65Xvx6Sguu834H2VL65SHBnp7PgZhM1d6iyHlhW-K7qSG0a6rw", "dev_wSdx61nx.", "removed", null], ["s1:_lUdyFCqJ0khAsf3BepVzz54II9RW-Ra218dCunul9ltpIH-6gg", "dev_DjVQNzYn.", "on", null], ["s1:3kCHi4y6bEN2yPyc3YN3UV7grHZQIJPXUjw3W-wg97J0ZEYjg18ArZ-thdLxhvHppm0fPsI4", "dev_FD6pOnZh.", "on", null]], "records": {"wallet": {"dev_DjVQNzYn.": 1, "dev_FD6pOnZh.": 1}}}

- screenshots allowed in org.plentysoftware.wallet before its first start (su)

- uninstalled and installed again: {"devices": [["s1:65Xvx6Sguu834H2VL65SHBnp7PgZhM1d6iyHlhW-K7qSG0a6rw", "dev_wSdx61nx.", "removed", null], ["s1:_lUdyFCqJ0khAsf3BepVzz54II9RW-Ra218dCunul9ltpIH-6gg", "dev_DjVQNzYn.", "on", null], ["s1:3kCHi4y6bEN2yPyc3YN3UV7grHZQIJPXUjw3W-wg97J0ZEYjg18ArZ-thdLxhvHppm0fPsI4", "dev_FD6pOnZh.", "on", null]], "records": {"wallet": {"dev_DjVQNzYn.": 1, "dev_FD6pOnZh.": 1}}}

![reinstalled: main screen](shots/007-reinstalled-main-screen.png)  
reinstalled: main screen

![Plenty Connect page](shots/008-plenty-connect-page.png)  
Plenty Connect page

![Plenty Connect page: no Disconnect this app](shots/009-plenty-connect-page-no-disconnect-this-app.png)  
Plenty Connect page: no Disconnect this app
# The test household

- Declan (admin): the app on the emulator joins as him.
- Sam: shares a calendar (Sam's footy), a note (Holiday ideas) and a list (Camping gear) with Declan, can edit;
  keeps a diary note and a text to himself (Declan must not see them).
- The household: Family calendar (with Dinner at Nan's), School terms (a calendar link, from the server),
  Groceries shopping list, a Wi-Fi note (view only), Aunty May (a family contact), a library card in Wallet.
- Declan's old phone (removed from the server): one of each thing for every app, "From your old phone (…)". They must come back.
- Declan's work phone (still on the server): one of each, "From your other phone (…)". They stay that phone's.
- Recordings (with their audio): from the old phone, a plain one, a WAV meeting with a description, transcript and markers, a FLAC
  song idea and a 41 MB WAV lecture (sent in pieces); one from the work phone; and "Sam's voice memo" shared with Declan, view only.
- Recipes: a meal on the plan with each recipe. Warranty: a warranty. Plants: a home with a plant in it. Files: Declan's settings with two clouds, from the old phone.
- Talk: a contact, a call and a text from each phone (and the same for Contacts, Phone and Messages on their own).

## Server log
```
plenty-connect: not set up yet. Open the web page and use this setup code: TEST-HOUS-EHLD
Plenty Connect 0.35.5 on port 8787, data in /data
```
