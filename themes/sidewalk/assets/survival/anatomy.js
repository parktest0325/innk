// B123. Anatomical sides are independent of the current camera bearing.
// Positive lateral in the gait and combat rigs means the survivor's left.
export const codeAt = (body, part) => (body >>> (4 * (part - 1))) & 15;
export const armPart = (side) => (side > 0 ? 3 : 4);
export const legPart = (side) => (side > 0 ? 5 : 6);
export const hasLegWound = (p, side) => {
  const code = codeAt(p.body, legPart(side));
  return !!(code & 3) && !(code & 4);
};
export function strideFactor(p) {
  return 1 - 0.18 * (Number(hasLegWound(p, -1)) + Number(hasLegWound(p, 1)));
}
