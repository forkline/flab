import { diff } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const changes = diff(place)
  changes.show(`diff --git a/src/receipt.ts b/src/receipt.ts
@@ -18,3 +18,3 @@ export function subtotal(lines: Line[]) {
 export function total(receipt: Receipt, taxRate: number) {
-  return Math.round(subtotal(receipt.lines) * (1 + taxRate))
+  return roundHalfEven(subtotal(receipt.lines) * (1 + taxRate))
 }
`)
  return changes
}
