// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os desenhos do pacote para baixar (scripts/gerar-dmg, ADR 0049): o ícone do APK Runtime.app, o
// fundo da janela do DMG e uma montagem dela com os ícones no lugar, para conferir sem abrir o
// Finder.
//
//   desenhar icone PASTA.iconset
//   desenhar fundo SAIDA.png ESCALA LARGURA ALTURA X1 Y1 X2 Y2 FONTE.ttf
//   desenhar montagem SAIDA.png FUNDO.png LADO TITULO ICONE1 X1 Y1 NOME1 ICONE2 X2 Y2 NOME2
//
// O texto do fundo vai no download, e por isso usa a fonte do pacote; o da montagem usa a do macOS.
// Os pontos contam de cima para baixo, como no Finder, e os da montagem saem em dobro.

#include <CoreGraphics/CoreGraphics.h>
#include <CoreText/CoreText.h>
#include <ImageIO/ImageIO.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const CGFloat kBarra = 28;

static _Noreturn void Falhar(const char* motivo) {
  fprintf(stderr, "desenhar: %s\n", motivo);
  exit(1);
}

static CGContextRef Tela(size_t largura, size_t altura) {
  CGColorSpaceRef cores = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
  CGContextRef tela = CGBitmapContextCreate(NULL, largura, altura, 8, 0, cores,
                                            (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
  CGColorSpaceRelease(cores);
  if (tela == NULL) Falhar("sem memória para o desenho");
  return tela;
}

static CFURLRef Arquivo(const char* caminho) {
  CFURLRef url = CFURLCreateFromFileSystemRepresentation(NULL, (const UInt8*)caminho,
                                                         (CFIndex)strlen(caminho), false);
  if (url == NULL) Falhar(caminho);
  return url;
}

static void Gravar(CGContextRef tela, const char* caminho, double escala) {
  CGImageRef imagem = CGBitmapContextCreateImage(tela);
  CFURLRef url = Arquivo(caminho);
  CGImageDestinationRef destino =
      CGImageDestinationCreateWithURL(url, CFSTR("public.png"), 1, NULL);
  if (destino == NULL) Falhar(caminho);
  const double pontos = 72 * escala;
  CFNumberRef numero = CFNumberCreate(NULL, kCFNumberDoubleType, &pontos);
  const void* nomes[] = {kCGImagePropertyDPIWidth, kCGImagePropertyDPIHeight};
  const void* valores[] = {numero, numero};
  CFDictionaryRef opcoes = CFDictionaryCreate(
      NULL, nomes, valores, 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
  CGImageDestinationAddImage(destino, imagem, opcoes);
  if (!CGImageDestinationFinalize(destino)) Falhar(caminho);
  CFRelease(opcoes);
  CFRelease(numero);
  CFRelease(destino);
  CFRelease(url);
  CGImageRelease(imagem);
  CGContextRelease(tela);
}

// A maior imagem do arquivo: um .icns tem uma de cada tamanho.
static CGImageRef Ler(const char* caminho) {
  CFURLRef url = Arquivo(caminho);
  CGImageSourceRef fonte = CGImageSourceCreateWithURL(url, NULL);
  CGImageRef maior = NULL;
  const size_t quantas = fonte == NULL ? 0 : CGImageSourceGetCount(fonte);
  for (size_t i = 0; i < quantas; i++) {
    CGImageRef imagem = CGImageSourceCreateImageAtIndex(fonte, i, NULL);
    if (imagem == NULL) continue;
    if (maior != NULL && CGImageGetWidth(maior) >= CGImageGetWidth(imagem)) {
      CGImageRelease(imagem);
      continue;
    }
    CGImageRelease(maior);
    maior = imagem;
  }
  if (fonte != NULL) CFRelease(fonte);
  CFRelease(url);
  if (maior == NULL) Falhar(caminho);
  return maior;
}

static void Cor(CGContextRef tela, unsigned rgb, CGFloat opacidade) {
  const CGFloat r = ((rgb >> 16) & 0xff) / 255.0, g = ((rgb >> 8) & 0xff) / 255.0,
                b = (rgb & 0xff) / 255.0;
  CGContextSetRGBFillColor(tela, r, g, b, opacidade);
  CGContextSetRGBStrokeColor(tela, r, g, b, opacidade);
}

static void Degrade(CGContextRef tela, unsigned em_cima, unsigned em_baixo, CGFloat altura) {
  CGFloat partes[8];
  const unsigned cores[] = {em_cima, em_baixo};
  for (int i = 0; i < 2; i++) {
    for (int c = 0; c < 3; c++) partes[4 * i + c] = ((cores[i] >> (16 - 8 * c)) & 0xff) / 255.0;
    partes[4 * i + 3] = 1;
  }
  CGColorSpaceRef espaco = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
  CGGradientRef degrade = CGGradientCreateWithColorComponents(espaco, partes, NULL, 2);
  CGContextDrawLinearGradient(tela, degrade, CGPointMake(0, altura), CGPointZero, 0);
  CGGradientRelease(degrade);
  CGColorSpaceRelease(espaco);
}

static void Caixa(CGContextRef tela, CGRect lugar, CGFloat raio) {
  CGPathRef caminho = CGPathCreateWithRoundedRect(lugar, raio, raio, NULL);
  CGContextAddPath(tela, caminho);
  CGPathRelease(caminho);
}

static CTFontRef DoSistema(CGFloat tamanho, bool forte) {
  return CTFontCreateUIFontForLanguage(forte ? kCTFontUIFontEmphasizedSystem : kCTFontUIFontSystem,
                                       tamanho, CFSTR("pt-BR"));
}

// A fonte do arquivo, que é variável, no peso dado.
static CTFontRef DoArquivo(const char* caminho, CGFloat tamanho, int peso) {
  CFURLRef url = Arquivo(caminho);
  CFArrayRef achadas = CTFontManagerCreateFontDescriptorsFromURL(url);
  CFRelease(url);
  if (achadas == NULL || CFArrayGetCount(achadas) == 0) Falhar(caminho);
  const int kPeso = 'wght';
  CFNumberRef eixo = CFNumberCreate(NULL, kCFNumberIntType, &kPeso);
  CTFontDescriptorRef no_peso =
      CTFontDescriptorCreateCopyWithVariation(CFArrayGetValueAtIndex(achadas, 0), eixo, peso);
  CTFontRef fonte = CTFontCreateWithFontDescriptor(no_peso, tamanho, NULL);
  CFRelease(no_peso);
  CFRelease(eixo);
  CFRelease(achadas);
  return fonte;
}

// Centrado em x, com a linha de base em y. Fica com a fonte.
static void Escrever(CGContextRef tela, const char* texto, CTFontRef fonte, CGFloat x, CGFloat y) {
  const void* nomes[] = {kCTFontAttributeName, kCTForegroundColorFromContextAttributeName};
  const void* valores[] = {fonte, kCFBooleanTrue};
  CFDictionaryRef jeito = CFDictionaryCreate(
      NULL, nomes, valores, 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
  CFStringRef escrito = CFStringCreateWithCString(NULL, texto, kCFStringEncodingUTF8);
  CFAttributedStringRef com_jeito = CFAttributedStringCreate(NULL, escrito, jeito);
  CTLineRef linha = CTLineCreateWithAttributedString(com_jeito);
  const double largura = CTLineGetTypographicBounds(linha, NULL, NULL, NULL);
  CGContextSetTextPosition(tela, x - largura / 2, y);
  CTLineDraw(linha, tela);
  CFRelease(linha);
  CFRelease(com_jeito);
  CFRelease(escrito);
  CFRelease(jeito);
  CFRelease(fonte);
}

// Uma janela de computador com um app dentro, na forma dos ícones do macOS: 824 de 1024 pontos.
static void DesenharIcone(CGContextRef tela) {
  const CGRect base = CGRectMake(100, 100, 824, 824);
  CGContextSaveGState(tela);
  CGContextSetShadowWithColor(tela, CGSizeMake(0, -10), 24, CGColorGetConstantColor(kCGColorBlack));
  Cor(tela, 0x123c69, 1);
  Caixa(tela, base, 186);
  CGContextFillPath(tela);
  CGContextRestoreGState(tela);

  CGContextSaveGState(tela);
  Caixa(tela, base, 186);
  CGContextClip(tela);
  Degrade(tela, 0x2f7de1, 0x123c69, 1024);
  CGContextRestoreGState(tela);

  const CGRect janela = CGRectMake(236, 272, 552, 480);
  Cor(tela, 0xffffff, 1);
  Caixa(tela, janela, 56);
  CGContextFillPath(tela);
  CGContextSaveGState(tela);
  Caixa(tela, janela, 56);
  CGContextClip(tela);
  Cor(tela, 0xd5e2f2, 1);
  CGContextFillRect(tela, CGRectMake(236, 652, 552, 100));
  CGContextRestoreGState(tela);
  Cor(tela, 0x2a5f9e, 1);
  for (int i = 0; i < 3; i++) {
    CGContextFillEllipseInRect(tela, CGRectMake(280 + 52 * i, 686, 32, 32));
  }

  const CGRect app = CGRectMake(402, 344, 220, 220);
  CGContextSaveGState(tela);
  Caixa(tela, app, 58);
  CGContextClip(tela);
  CGContextTranslateCTM(tela, 0, 344);
  Degrade(tela, 0x35c69a, 0x159570, 220);
  CGContextRestoreGState(tela);
  Cor(tela, 0xffffff, 1);
  CGContextSetLineWidth(tela, 24);
  CGContextSetLineJoin(tela, kCGLineJoinRound);
  CGContextMoveToPoint(tela, 484, 400);
  CGContextAddLineToPoint(tela, 484, 508);
  CGContextAddLineToPoint(tela, 566, 454);
  CGContextClosePath(tela);
  CGContextDrawPath(tela, kCGPathFillStroke);
}

static void Icone(const char* pasta) {
  for (int lado = 16; lado <= 512; lado *= 2) {
    for (int escala = 1; escala <= 2; escala++) {
      const int pixels = lado * escala;
      CGContextRef tela = Tela((size_t)pixels, (size_t)pixels);
      CGContextScaleCTM(tela, pixels / 1024.0, pixels / 1024.0);
      DesenharIcone(tela);
      char caminho[4096];
      snprintf(caminho, sizeof(caminho), "%s/icon_%dx%d%s.png", pasta, lado, lado,
               escala == 2 ? "@2x" : "");
      Gravar(tela, caminho, escala);
    }
  }
}

static void Fundo(char** a) {
  const double escala = atof(a[1]), largura = atof(a[2]), altura = atof(a[3]);
  const double x1 = atof(a[4]), y = altura - atof(a[5]), x2 = atof(a[6]);
  CGContextRef tela = Tela((size_t)(largura * escala), (size_t)(altura * escala));
  CGContextScaleCTM(tela, escala, escala);
  Degrade(tela, 0xf7f9fc, 0xe3eaf3, altura);
  Cor(tela, 0x1d2b3a, 1);
  Escrever(tela, "Arraste o APK Runtime para a pasta Aplicativos", DoArquivo(a[8], 18, 600),
           largura / 2, altura - 56);
  Cor(tela, 0x4b5a6b, 1);
  Escrever(tela, "Depois, abra-o por lá.", DoArquivo(a[8], 14, 400), largura / 2, altura - 80);

  const double meio = (x1 + x2) / 2, metade = 34;
  Cor(tela, 0x2f7de1, 1);
  CGContextSetLineWidth(tela, 7);
  CGContextSetLineCap(tela, kCGLineCapRound);
  CGContextSetLineJoin(tela, kCGLineJoinRound);
  CGContextMoveToPoint(tela, meio - metade, y);
  CGContextAddLineToPoint(tela, meio + metade, y);
  CGContextMoveToPoint(tela, meio + metade - 20, y + 20);
  CGContextAddLineToPoint(tela, meio + metade, y);
  CGContextAddLineToPoint(tela, meio + metade - 20, y - 20);
  CGContextStrokePath(tela);
  Gravar(tela, a[0], escala);
}

static void Montagem(char** a) {
  const double escala = 2, lado = atof(a[2]);
  CGImageRef fundo = Ler(a[1]);
  const double largura = (double)CGImageGetWidth(fundo) / escala;
  const double altura = (double)CGImageGetHeight(fundo) / escala;
  CGContextRef tela = Tela((size_t)(largura * escala), (size_t)((altura + kBarra) * escala));
  CGContextScaleCTM(tela, escala, escala);
  Caixa(tela, CGRectMake(0, 0, largura, altura + kBarra), 10);
  CGContextClip(tela);
  Cor(tela, 0xececec, 1);
  CGContextFillRect(tela, CGRectMake(0, altura, largura, kBarra));
  const unsigned luzes[] = {0xff5f57, 0xfebc2e, 0x28c840};
  for (int i = 0; i < 3; i++) {
    Cor(tela, luzes[i], 1);
    CGContextFillEllipseInRect(tela, CGRectMake(9 + 20 * i, altura + 8, 12, 12));
  }
  Cor(tela, 0x3c3c3c, 1);
  Escrever(tela, a[3], DoSistema(13, true), largura / 2, altura + 9);
  CGContextDrawImage(tela, CGRectMake(0, 0, largura, altura), fundo);
  CGImageRelease(fundo);
  for (char** item = a + 4; item < a + 12; item += 4) {
    const double x = atof(item[1]), y = altura - atof(item[2]);
    CGImageRef icone = Ler(item[0]);
    CGContextDrawImage(tela, CGRectMake(x - lado / 2, y - lado / 2, lado, lado), icone);
    CGImageRelease(icone);
    Cor(tela, 0x000000, 1);
    Escrever(tela, item[3], DoSistema(13, false), x, y - lado / 2 - 16);
  }
  Gravar(tela, a[0], escala);
}

int main(int argc, char** argv) {
  if (argc == 3 && strcmp(argv[1], "icone") == 0) {
    Icone(argv[2]);
  } else if (argc == 11 && strcmp(argv[1], "fundo") == 0) {
    Fundo(argv + 2);
  } else if (argc == 14 && strcmp(argv[1], "montagem") == 0) {
    Montagem(argv + 2);
  } else {
    Falhar("uso: icone, fundo ou montagem, com as medidas (veja o começo de desenhar.c)");
  }
  return 0;
}
