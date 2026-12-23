import { faviconHref, faviconSvg } from '../lib/favicon'
import { applyFavicon, applyTheme } from '../lib/apply-theme'
import { wcagContrastRatio, isColor, readableOnLightBackground } from './color'

describe('theme colors', () => {
  it('accepts only #rrggbb', () => {
    expect(isColor('#3760c9')).toBe(true)
    expect(isColor('#3760C9')).toBe(true)
    expect(isColor('3760c9')).toBe(false)
    expect(isColor('#376')).toBe(false)
  })

  it('measures the contrast of a primary against the light background', () => {
    expect(wcagContrastRatio('#000000', '#ffffff')).toBeCloseTo(21)
    expect(readableOnLightBackground('#3760c9')).toBe(true)
    expect(readableOnLightBackground('#f5e663')).toBe(false)
  })
})

describe('applyTheme', () => {
  it('sets the theme variables', () => {
    applyTheme({ primary: '#aa0000', secondary: '#00aa00' })
    expect(document.documentElement.style.getPropertyValue('--theme-primary')).toBe('#aa0000')
    expect(document.documentElement.style.getPropertyValue('--theme-secondary')).toBe('#00aa00')
  })
})

describe('applyFavicon', () => {
  it('draws a single favicon in the given color', () => {
    applyFavicon('#aa0000')
    const icon = document.querySelector<HTMLLinkElement>('link[rel="icon"]')
    expect(icon?.getAttribute('href')).toBe(faviconHref('#aa0000'))
    expect(faviconSvg('#aa0000')).toContain('stroke="#aa0000"')
    applyFavicon('#0000aa')
    expect(document.querySelectorAll('link[rel="icon"]')).toHaveLength(1)
  })
})
