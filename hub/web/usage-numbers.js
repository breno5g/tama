/** Sums what the hub tells by day and model. */
export function totals(days, by) {
  const sums = new Map()
  for (const row of days) {
    const sum = sums.get(row[by]) ?? { cost: 0, tokens: 0, is_priced: true }
    sums.set(row[by], { cost: sum.cost + row.cost, tokens: sum.tokens + row.tokens, is_priced: sum.is_priced && row.is_priced })
  }
  return sums
}

/** When a window of `length` seconds ends before its reset if used as fast as so far; otherwise nothing. */
export function runsOutAt({ used_percentage: used, resets_at: resetsAt }, length, now) {
  const elapsed = length - (resetsAt - now)
  // Too early to tell a pace.
  if (used >= 100 || used <= 0 || elapsed < length / 20) return
  const end = now + (100 - used) * elapsed / used
  return end < resetsAt ? end : undefined
}
