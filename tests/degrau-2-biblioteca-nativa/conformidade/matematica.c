// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As funções de <math.h> e <fenv.h>. As exatas são comparadas bit a bit; as transcendentes, com a
// folga de 2 ulp, porque o último bit muda de uma libm para outra.

#include <fenv.h>
#include <float.h>
#include <limits.h>
#include <math.h>

#include "casos.h"

void sincos(double, double*, double*);
void sincosf(float, float*, float*);

static int perto(double valor, double esperado) {
  return __builtin_fabs(valor - esperado) <= 2 * DBL_EPSILON * __builtin_fabs(esperado);
}

static int perto_f(float valor, float esperado) {
  return __builtin_fabsf(valor - esperado) <= 2 * FLT_EPSILON * __builtin_fabsf(esperado);
}

CASO(trigonometria) {
  CONFERIR(perto(sin(1), 0.8414709848078965) && perto(cos(1), 0.5403023058681398));
  CONFERIR(perto(tan(1), 1.5574077246549023) && perto(asin(0.5), 0.5235987755982989));
  CONFERIR(perto(acos(0.5), 1.0471975511965979) && perto(atan(1), 0.7853981633974483));
  CONFERIR(perto(atan2(1, -1), 2.356194490192345) && perto(sin(1e22), -0.8522008497671888));
  CONFERIR(perto_f(sinf(1), 0.84147098f) && perto_f(cosf(1), 0.54030231f));
  CONFERIR(perto_f(tanf(1), 1.5574077f) && perto_f(acosf(0.5f), 1.0471976f));
  CONFERIR(perto_f(atanf(1), 0.78539816f) && perto_f(atan2f(1, -1), 2.3561945f));
  double s = 0;
  double c = 0;
  sincos(1, &s, &c);
  CONFERIR(perto(s, 0.8414709848078965) && perto(c, 0.5403023058681398));
  float sf = 0;
  float cf = 0;
  sincosf(1, &sf, &cf);
  CONFERIR(perto_f(sf, 0.84147098f) && perto_f(cf, 0.54030231f));
  return NULL;
}

CASO(hiperbolicas) {
  CONFERIR(perto(sinh(1), 1.1752011936438014) && perto(cosh(1), 1.5430806348152437));
  CONFERIR(perto(tanh(1), 0.7615941559557649) && perto(asinh(1), 0.881373587019543));
  CONFERIR(perto(acosh(2), 1.3169578969248166) && perto(atanh(0.5), 0.5493061443340549));
  CONFERIR(perto_f(tanhf(1), 0.76159416f));
  return NULL;
}

CASO(exponenciais) {
  CONFERIR(perto(exp(1), 2.718281828459045) && exp2(10) == 1024 && perto_f(expf(1), 2.7182818f));
  CONFERIR(perto(expm1(1e-10), 1.00000000005e-10) && perto_f(expm1f(1e-5f), 1.000005e-5f));
  CONFERIR(perto(log(10), 2.302585092994046) && log10(1000) == 3 && log2(8) == 3);
  CONFERIR(perto(log1p(1e-10), 9.9999999995e-11) && perto_f(logf(10), 2.3025851f));
  CONFERIR(pow(2, 10) == 1024 && pow(0, 0) == 1 && powf(2, 0.5f) == 1.4142135f);
  CONFERIR(isinf(exp(1000)) && isinf(log(0)) && isnan(log(-1)) && isnan(pow(-1, 0.5)));
  CONFERIR(perto_f(erfcf(0.5f), 0.47950012f));
  return NULL;
}

CASO(raizes_e_partes) {
  CONFERIR(sqrt(2) == 1.4142135623730951 && cbrt(27) == 3 && hypot(3, 4) == 5);
  CONFERIR(hypotf(3, 4) == 5 && sqrtl(2.0L) == 1.41421356237309504880168872420969807857L);
  CONFERIR(ceil(-1.5) == -1 && floor(-1.5) == -2 && trunc(-1.5) == -1);
  CONFERIR(fmod(-7, 3) == -1 && fmodf(7, 3) == 1);
  CONFERIR(remainder(7, 4) == -1 && remainderf(5, 3) == -1);
  int expoente = 0;
  double inteira = 0;
  CONFERIR(frexp(12, &expoente) == 0.75 && expoente == 4 && ldexp(0.75, 4) == 12);
  CONFERIR(modf(-3.25, &inteira) == -0.25 && inteira == -3);
  CONFERIR(ilogb(1024) == 10 && ilogb(0) == FP_ILOGB0 && ilogb(NAN) == FP_ILOGBNAN);
  CONFERIR(nextafter(1, 2) == 1 + DBL_EPSILON && nextafterf(1, 2) == 1 + FLT_EPSILON);
  CONFERIR(isnan(nan("")) && isnan(nanf("")));
  return NULL;
}

// As marcas têm no Android os bits do FPSR, e o macOS usa os mesmos.
CASO(excecoes) {
  CONFERIR(feclearexcept(FE_ALL_EXCEPT) == 0 && fetestexcept(FE_ALL_EXCEPT) == 0);
  volatile double zero = 0;
  volatile double um = 1;
  volatile double resultado = um / zero;
  CONFERIR(isinf(resultado) && fetestexcept(FE_ALL_EXCEPT) == FE_DIVBYZERO);
  CONFERIR(feclearexcept(FE_DIVBYZERO) == 0 && fetestexcept(FE_DIVBYZERO) == 0);
  return NULL;
}

const struct caso kMatematica[] = {
    {"matemática: trigonometria", trigonometria}, {"matemática: hiperbólicas", hiperbolicas},
    {"matemática: exponenciais", exponenciais},   {"matemática: raízes e partes", raizes_e_partes},
    {"matemática: exceções", excecoes},           {NULL, NULL},
};
