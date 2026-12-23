// Facts about the running app that do not change while it runs.

import { getAppInfo, type AppInfo } from '../../shared/api';

let info: AppInfo = { version: '', platform: 'macos', appleSpeech: false, permissionCommand: null, damaged: [] };

export async function loadAppInfo() {
  info = await getAppInfo();
  // lets CSS make room for the macOS window buttons
  document.documentElement.dataset.platform = info.platform;
}

export const appInfo = (): AppInfo => info;
