import Mathlib.Data.Real.Basic
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring
import Mathlib.Tactic.NormNum
import Mathlib.Algebra.BigOperators.Ring

open scoped BigOperators
namespace Downlink

-- A unit-modulus local oscillator preserves complex power.
theorem mixer (i q c s : ℝ) (h : c^2 + s^2 = 1) :
    (i*c + q*s)^2 + (q*c - i*s)^2 = i^2 + q^2 := by
  calc
    _ = (i^2 + q^2)*(c^2+s^2) := by ring
    _ = _ := by rw [h, mul_one]

-- Energy identity at a radix-2 FFT butterfly with a unit twiddle.
theorem butterfly (a b i q c s : ℝ) (h : c^2+s^2 = 1) :
    (a+(i*c+q*s))^2 + (b+(q*c-i*s))^2 +
    ((a-(i*c+q*s))^2 + (b-(q*c-i*s))^2) =
    2*(a^2+b^2+i^2+q^2) := by
  linarith [mixer i q c s h]

-- Given the FFT energy identity, summing the displayed linear bin powers
-- recovers the mean normalized time-domain power before dB conversion.
theorem spectrum (x y : Fin 2048 → ℝ) (r : ℝ)
    (h : (∑ k, y k) = 2048 * ∑ j, x j) :
    (∑ k, y k / (2048*r)^2) = (∑ j, x j) / 2048 / r^2 := by
  rw [← Finset.sum_div, h, mul_pow, ← div_div]
  ring

theorem spacing : (2457600000:ℝ) / 2048 = 1200000 := by norm_num
theorem band (k : ℝ) (lo : 0 ≤ k) (hi : k ≤ 7) :
    228800000 ≤ 353800000 + 250000000*k - 125000000 ∧
    353800000 + 250000000*k + 125000000 ≤ 2228800000 := by
  constructor <;> linarith

theorem sample_clock (epoch : ℝ) :
    epoch * (250 / 480) / 250000000 = epoch / 480000000 := by ring

theorem duration : (12500000 : ℝ) / 250000000 = 50 / 1000 := by norm_num
theorem peak (old current : ℝ) : current ≤ max old current := le_max_right _ _
end Downlink
