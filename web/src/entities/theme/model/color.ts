export const defaultColor = '#3760c9'

export function isColor(text: string): boolean {
  return /^#[0-9a-f]{6}$/i.test(text)
}

export function wcagRelativeLuminance(color: string): number {
  const channels = [1, 3, 5].map((start) => parseInt(color.slice(start, start + 2), 16) / 255)
  const [red = 0, green = 0, blue = 0] = channels.map((channel) =>
    channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4,
  )
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue
}

export function wcagContrastRatio(left: string, right: string): number {
  const [light, dark] = [wcagRelativeLuminance(left), wcagRelativeLuminance(right)].sort((a, b) => b - a) as [
    number,
    number,
  ]
  return (light + 0.05) / (dark + 0.05)
}

const wcagMinimumContrastForUiComponents = 3

export function readableOnLightBackground(color: string): boolean {
  return wcagContrastRatio(color, '#fcfcfc') >= wcagMinimumContrastForUiComponents
}
