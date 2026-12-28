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
-- A complex FFT can be represented as a real matrix on stacked I and Q.
-- This argument assumes scaled column orthogonality, not the energy law.
theorem orthogonal_energy {ι : Type} [Fintype ι] [DecidableEq ι]
    (A : ι → ι → ℝ) (x : ι → ℝ)
    (orth : ∀ j k, (∑ i, A i j * A i k) = if j = k then (2048 : ℝ) else 0) :
    (∑ i, (∑ j, A i j * x j)^2) = 2048 * ∑ j, (x j)^2 := by
  have expand : ∀ i, (∑ j, A i j * x j)^2 =
      ∑ j, ∑ k, A i j * A i k * (x j * x k) := by
    intro i
    rw [pow_two, Finset.sum_mul]
    apply Finset.sum_congr rfl
    intro j _
    rw [Finset.mul_sum]
    apply Finset.sum_congr rfl
    intro k _
    ring
  simp_rw [expand]
  rw [Finset.sum_comm, Finset.mul_sum]
  apply Finset.sum_congr rfl
  intro j _
  rw [Finset.sum_comm]
  simp_rw [← Finset.sum_mul, orth]
  simp [ite_mul, pow_two]

-- Every accepted ECEF ground candidate must be close to the WGS84 surface.
theorem surface_gate (h : ℝ) (gate : |h| < 100) : -100 < h ∧ h < 100 :=
  abs_lt.mp gate


-- Half-open non-pilot resource intervals. Bounds assume the table width.
theorem next_word (start width count j : ℕ) (positive : 0 < width)
    (inside : j < count) (bound : start + width * count ≤ 300 * 1004) :
    start + width * j < start + width * (j+1) ∧
    start + width * (j+1) ≤ 301200 := by
  constructor
  · exact Nat.add_lt_add_left (Nat.mul_lt_mul_of_pos_left (Nat.lt_succ_self j) positive) _
  · exact le_trans (Nat.add_le_add_left (Nat.mul_le_mul_left width inside) start) bound

theorem frame_ticks (n correction : ℝ) :
    (n * 720000 + 4719600 - correction) * 50 / 27 =
      (n / 750 + (4719600 - correction) / 540000000) * 1000000000 := by ring

-- Linear power is conserved under the sum over a finite band partition.
theorem group_power {ι : Type} [Fintype ι] (bin : ι → Fin 256) (p : ι → ℝ) :
    (∑ b : Fin 256, ∑ i, if bin i = b then p i else 0) = ∑ i, p i := by
  rw [Finset.sum_comm]
  simp


-- Flattening is injective on valid non-pilot ordinals.
theorem grid_injective (s t q r : ℕ) (hq : q < 1004) (hr : r < 1004)
    (h : 1004 * s + q = 1004 * t + r) : s = t ∧ q = r := by
  have eq : s = t := by
    rcases lt_trichotomy s t with hlt | heq | hgt
    · have hst : s + 1 ≤ t := hlt
      linarith
    · exact heq
    · have hts : t + 1 ≤ s := hgt
      linarith
  exact ⟨eq, by rw [eq] at h; exact Nat.add_left_cancel h⟩

theorem grid_count : (300 : ℕ) * (1024 - 16 - 4) = 301200 := by norm_num

-- Equation 17: subtracting a constant reference score preserves comparisons.
theorem prefix_comparison (a b baseline : ℝ) :
    a ≤ b ↔ a - baseline ≤ b - baseline := by
  constructor <;> intro h <;> linarith

-- A 12-bit descriptor consists of a positive length and its end bit.
theorem descriptor_unique (m n a b : ℕ) (ha : a ≤ 1) (hb : b ≤ 1)
    (h : 2 * m + a = 2 * n + b) : m = n ∧ a = b := by
  have eq : m = n := by
    rcases lt_trichotomy m n with hlt | heq | hgt
    · have hs : m + 1 ≤ n := hlt
      linarith
    · exact heq
    · have hs : n + 1 ≤ m := hgt
      linarith
  exact ⟨eq, by rw [eq] at h; exact Nat.add_left_cancel h⟩

-- Two consecutive positive children are disjoint and bounded.
theorem children_bounded (base prior m n rest capacity : ℕ)
    (hm : 0 < m) (hn : 0 < n)
    (h : base + prior + m + n + rest ≤ capacity) :
    base + prior < base + prior + m ∧
    base + prior + m < base + prior + m + n ∧
    base + prior + m + n ≤ capacity := by
  constructor
  · exact Nat.lt_add_of_pos_right hm
  · exact ⟨Nat.lt_add_of_pos_right hn, le_trans (Nat.le_add_right _ _) h⟩

-- Once allocation and record boundaries close, there is only one padding length.
theorem padding_unique (header records capacity p q : ℕ)
    (hp : header + records + p = capacity)
    (hq : header + records + q = capacity) : p = q :=
  Nat.add_left_cancel (hp.trans hq.symm)

-- Bit ranges for a modern unit, its group key and the trailer.
theorem unit_key_bound (j n : ℕ) (hj : j < n) :
    161 + 60*j + 16 < 161 + 60*j + 30 ∧
    161 + 60*j + 30 ≤ 161 + 60*n := by
  have h : j + 1 ≤ n := hj
  constructor <;> linarith

-- A single observation with free additive frequency bias cannot distinguish
-- two geometric range rates. The scale includes the sign and RF wavelength.
theorem doppler_free_bias (scale r₁ r₂ bias : ℝ) :
    scale * r₁ + bias = scale * r₂ + (bias + scale * (r₁ - r₂)) := by ring

theorem doppler_linear_nuisance (model t a b offset drift : ℝ) :
    model + offset + drift * t =
    (model + a + b*t) + (offset-a) + (drift-b)*t := by ring

-- No injectivity assumption is available for the class-to-device map.
-- Even observing all three classes cannot distinguish these two models.
theorem class_assignment_ambiguous :
    ∃ f g : Fin 3 → Fin 3, f ≠ g ∧ Function.Injective f ∧ ¬ Function.Injective g := by
  refine ⟨id, fun _ => 0, ?_, fun _ _ h => h, ?_⟩
  · intro h
    have h1 : (1 : Fin 3) = 0 := congrFun h 1
    exact (by decide : (1 : Fin 3) ≠ 0) h1
  · intro h
    have h1 : (1 : Fin 3) = 0 := @h 1 0 rfl
    exact (by decide : (1 : Fin 3) ≠ 0) h1

-- Fragment headers are charged to the fragment bin.
theorem m28_split_conservation (outer n body a b other width : ℕ)
    (h : a + b = width) :
    outer + 20*n + body + a + b + other =
    outer + 20*n + body + width + other := by
  rw [← h, ← Nat.add_assoc (outer + 20*n + body) a b]

theorem m28_observed_partition :
    279 + 20 * 163 + 201999 + 6142 = (189 : ℕ) * 1120 := by decide

-- Removing the last-descriptor flag preserves the full length field.
theorem m28_length_flag (width flag : ℕ) (bound : flag < 2) :
    (2 * width + flag) / 2 = width := by
  rw [Nat.add_comm, Nat.add_mul_div_left _ _ (by decide : 0 < 2),
      Nat.div_eq_of_lt bound, Nat.zero_add]

theorem m28_gap_unique (a b n : ℕ) (h : a + n = b) : b - a = n := by
  rw [← h, Nat.add_sub_cancel_left]

-- Whole C2 spans only. Split fragments have their own accounting.
theorem c2_whole_partition :
    (41 + 40 + 34 + 39 : ℕ) * 1316 = 154 * 20 + 199584 := by decide

-- A differing pair in any subgroup rules out a common value at that position.
theorem column_mismatch {α : Type} (values : α → ℕ) (i j : α)
    (different : values i ≠ values j) :
    ¬ ∃ c : ℕ, ∀ k, values k = c := by
  rintro ⟨c, hc⟩
  exact different ((hc i).trans (hc j).symm)

-- Integer microseconds. Coverage is half open, including at a file boundary.
theorem sband_adjacent (a b c t : ℤ) (lo : a ≤ t) (hi : t < c) :
    (a ≤ t ∧ t < b ∧ ¬ (b ≤ t ∧ t < c)) ∨
    (b ≤ t ∧ t < c ∧ ¬ (a ≤ t ∧ t < b)) := by
  rcases lt_or_ge t b with h | h
  · exact Or.inl ⟨lo, h, fun p => (not_lt_of_ge p.1) h⟩
  · exact Or.inr ⟨h, hi, fun p => (not_lt_of_ge h) p.2⟩

theorem sband_gap (a b c d t : ℤ) (lo : b ≤ t) (hi : t < c) :
    ¬ (a ≤ t ∧ t < b) ∧ ¬ (c ≤ t ∧ t < d) := by
  exact ⟨fun p => (not_lt_of_ge lo) p.2, fun p => (not_lt_of_ge p.1) hi⟩

noncomputable def sbandHz (k : ℝ) : ℝ := 2067600000 + (k + 1/2 - 2604) * (520834 / 5208)

theorem sband_bounds (k : ℝ) (lo : 0 ≤ k) (hi : k ≤ 5207) :
    2067339583 < sbandHz k ∧ sbandHz k < 2067860417 := by
  unfold sbandHz
  constructor <;> linarith

theorem sband_spacing (k : ℝ) : sbandHz (k+1) - sbandHz k = 520834 / 5208 := by
  unfold sbandHz
  ring

-- Candidate slot arithmetic only. No claim about the content of the message.
theorem slot_before_boundary (f i d k : ℤ) (g : 1 ≤ i) (lo : 0 ≤ d) (hi : d < 4)
    (inside : 4*i+3 < k) : f < f+4*i+d ∧ f+4*i+d < f+k := by
  constructor <;> linarith

theorem slot_unique (i j d e : ℤ) (d0 : 0 ≤ d) (d4 : d < 4)
    (e0 : 0 ≤ e) (e4 : e < 4) (same : 4*i+d = 4*j+e) :
    i = j ∧ d = e := by
  have h : i = j := by
    rcases lt_trichotomy i j with a | a | a
    · linarith
    · exact a
    · linarith
  exact ⟨h, by linarith⟩

-- Conditional arithmetic for the period test and the byte split.
theorem countdown_boundary (f k p i j : ℤ) (hf : f = i*p+j) (hk : j+k=p) :
    f+k=(i+1)*p := by
  rw [hf, add_assoc, hk]
  ring

theorem period_from_odd_byte (b p : ℕ) (hb : b = 2*p+1) : b/2 = p := by
  omega

end Downlink
