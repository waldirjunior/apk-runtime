// SPDX-License-Identifier: MIT
// Adapted from the React Native template (react-native-community/template)
// and modified by the APK Runtime project; see third_party/react-native-template/LICENSE.

import { AppRegistry } from 'react-native';
import App from './App';
import { name } from './app.json';

console.log(`bundle: executado pelo ${global.HermesInternal ? 'Hermes' : 'outro motor'}`);

AppRegistry.registerComponent(name, () => App);
