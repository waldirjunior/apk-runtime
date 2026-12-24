// SPDX-License-Identifier: MIT
// Adapted from the React Native template (react-native-community/template)
// and modified by the APK Runtime project; see third_party/react-native-template/LICENSE.

const { getDefaultConfig, mergeConfig } = require('@react-native/metro-config');

module.exports = mergeConfig(getDefaultConfig(__dirname), {
  maxWorkers: Number(process.env.METRO_MAX_WORKERS ?? 2),
});
