// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import { useEffect, useRef, useState } from 'react';
import {
  Animated,
  AppState,
  Clipboard,
  Easing,
  FlatList,
  Pressable,
  StatusBar,
  StyleSheet,
  Text,
  TextInput,
  View,
  type ViewToken,
} from 'react-native';
import { SafeAreaProvider, useSafeAreaInsets } from 'react-native-safe-area-context';

const ITENS = Array.from({ length: 200 }, (_, indice) => indice + 1);
const VOLTA_MS = 2000;
const TEMPORIZADOR_MS = 1000;

function App() {
  return (
    <SafeAreaProvider>
      <StatusBar barStyle="dark-content" />
      <Tela />
    </SafeAreaProvider>
  );
}

function Tela() {
  const margens = useSafeAreaInsets();
  const [cliques, setCliques] = useState(0);
  const [texto, setTexto] = useState('');

  useEffect(() => {
    const ouvinte = AppState.addEventListener('change', (estado) =>
      console.log(`estado do app: ${estado}`),
    );
    return () => ouvinte.remove();
  }, []);

  const clicar = () => {
    const total = cliques + 1;
    setCliques(total);
    console.log(`contador: ${total}`);
    const inicio = performance.now();
    setTimeout(
      () => console.log(`temporizador ${total}: ${Math.round(performance.now() - inicio)} ms`),
      TEMPORIZADOR_MS,
    );
  };
  const digitar = (novo: string) => {
    setTexto(novo);
    console.log(`campo: ${novo}`);
  };
  const colar = async () => {
    const copiado = await Clipboard.getString();
    setTexto(copiado);
    console.log(`colado: ${copiado}`);
  };

  return (
    <View style={[styles.tela, { paddingTop: margens.top, paddingBottom: margens.bottom }]}>
      <Text testID="titulo" nativeID="titulo" style={styles.titulo}>
        React Native no macOS
      </Text>
      <View style={styles.linha}>
        <Botao testID="contador" titulo={`Cliques: ${cliques}`} aoClicar={clicar} />
        <Botao testID="colar" titulo="Colar" aoClicar={colar} />
      </View>
      <TextInput
        testID="campo"
        style={styles.campo}
        value={texto}
        onChangeText={digitar}
        onSelectionChange={({ nativeEvent: { selection } }) =>
          console.log(`seleção: ${selection.start} a ${selection.end}`)
        }
        placeholder="Digite aqui"
        placeholderTextColor="#6b7280"
      />
      <Animacao />
      <Lista />
    </View>
  );
}

function Botao(props: { testID: string; titulo: string; aoClicar: () => void }) {
  return (
    <Pressable
      testID={props.testID}
      accessibilityRole="button"
      onPress={props.aoClicar}
      style={({ pressed }) => [styles.botao, pressed && styles.botaoApertado]}
    >
      <Text style={styles.textoDoBotao}>{props.titulo}</Text>
    </Pressable>
  );
}

function Animacao() {
  const [ligada, setLigada] = useState(false);
  const volta = useRef(new Animated.Value(0)).current;

  useEffect(() => {
    if (!ligada) {
      return;
    }
    volta.setValue(0);
    const giro = Animated.loop(
      Animated.timing(volta, {
        toValue: 1,
        duration: VOLTA_MS,
        easing: Easing.linear,
        useNativeDriver: true,
      }),
    );
    giro.start();
    return () => giro.stop();
  }, [ligada, volta]);

  const alternar = () => {
    setLigada(!ligada);
    console.log(`animação: ${ligada ? 'desligada' : 'ligada'}`);
  };
  const rotate = volta.interpolate({ inputRange: [0, 1], outputRange: ['0deg', '360deg'] });

  return (
    <View style={styles.linha}>
      <Botao
        testID="animacao"
        titulo={ligada ? 'Parar animação' : 'Ligar animação'}
        aoClicar={alternar}
      />
      <View style={styles.palco}>
        <Animated.View testID="quadrado" style={[styles.quadrado, { transform: [{ rotate }] }]} />
      </View>
    </View>
  );
}

function Lista() {
  const aoMudarVisiveis = useRef(({ changed }: { changed: ViewToken<number>[] }) => {
    for (const { item, isViewable } of changed) {
      if (isViewable && (item === 1 || item === ITENS.length)) {
        console.log(`lista: item ${item} visível`);
      }
    }
  }).current;

  return (
    <FlatList
      testID="lista"
      style={styles.lista}
      data={ITENS}
      keyExtractor={String}
      renderItem={({ item }) => (
        <View style={styles.item}>
          <Text style={styles.textoDoItem}>Item {item}</Text>
        </View>
      )}
      onViewableItemsChanged={aoMudarVisiveis}
      viewabilityConfig={{ itemVisiblePercentThreshold: 100 }}
    />
  );
}

const styles = StyleSheet.create({
  tela: { flex: 1, backgroundColor: '#ffffff' },
  titulo: { fontSize: 22, fontWeight: '600', color: '#111827', margin: 16, marginBottom: 8 },
  linha: { flexDirection: 'row', alignItems: 'center', gap: 12, marginHorizontal: 16 },
  botao: {
    backgroundColor: '#1d4ed8',
    borderRadius: 8,
    paddingHorizontal: 16,
    paddingVertical: 10,
  },
  botaoApertado: { backgroundColor: '#1e3a8a' },
  textoDoBotao: { color: '#ffffff', fontSize: 16 },
  campo: {
    borderColor: '#9ca3af',
    borderRadius: 8,
    borderWidth: 1,
    color: '#111827',
    fontSize: 16,
    margin: 16,
    marginVertical: 12,
    paddingHorizontal: 12,
    paddingVertical: 8,
  },
  palco: { alignItems: 'center', flex: 1, justifyContent: 'center', padding: 8 },
  quadrado: { backgroundColor: '#f97316', borderRadius: 6, height: 32, width: 32 },
  lista: { borderTopColor: '#e5e7eb', borderTopWidth: 1, flex: 1, marginTop: 8 },
  item: {
    borderBottomColor: '#e5e7eb',
    borderBottomWidth: StyleSheet.hairlineWidth,
    height: 44,
    justifyContent: 'center',
    paddingHorizontal: 16,
  },
  textoDoItem: { color: '#374151', fontSize: 16 },
});

export default App;
