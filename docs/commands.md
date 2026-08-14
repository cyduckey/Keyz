## Command lines for the app

Building the app and running
`npx @tauri-apps/cli build`

Removing the previous version app from Applications
`rm -rf "/Applications/Keyz App.app"`
Copying the current version to the Application
`cp -r "/Users/rsg007/Keyz/keyz/src-tauri/target/release/bundle/macos/Keyz App.app" /Applications/`