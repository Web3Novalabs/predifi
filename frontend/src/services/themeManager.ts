/**
 * Theme Manager Service
 * 
 * Provides global dark theme toggle with persistence and consistent color token application.
 * 
 * Features:
 * - Toggle between light and dark themes
 * - Persist user preference to localStorage
 * - Apply theme tokens across the entire application
 * - Respect system preference as fallback
 * - Smooth theme transitions
 * 
 * @module themeManager
 */

export type ThemeMode = 'light' | 'dark' | 'system';

export interface ThemeConfig {
  mode: ThemeMode;
  preferSystemTheme: boolean;
  transitionDuration: number; // milliseconds
}

export interface ThemeState {
  currentTheme: 'light' | 'dark';
  mode: ThemeMode;
  isTransitioning: boolean;
}

/**
 * Color tokens for consistent theming across components
 */
export const LIGHT_THEME_TOKENS = {
  // Core colors
  background: '#ffffff',
  foreground: '#171717',
  
  // Card and surfaces
  card: 'hsl(0 0% 100%)',
  cardForeground: 'hsl(222.2 84% 4.9%)',
  
  // Popover
  popover: 'hsl(0 0% 100%)',
  popoverForeground: 'hsl(222.2 84% 4.9%)',
  
  // Primary (teal)
  primary: 'hsl(183 91% 47%)',
  primaryForeground: 'hsl(210 40% 98%)',
  
  // Secondary
  secondary: 'hsl(210 40% 96.1%)',
  secondaryForeground: 'hsl(222.2 47.4% 11.2%)',
  
  // Muted
  muted: 'hsl(210 40% 96.1%)',
  mutedForeground: 'hsl(215.4 16.3% 46.9%)',
  
  // Accent
  accent: 'hsl(210 40% 96.1%)',
  accentForeground: 'hsl(222.2 47.4% 11.2%)',
  
  // Destructive
  destructive: 'hsl(0 84.2% 60.2%)',
  destructiveForeground: 'hsl(210 40% 98%)',
  
  // Success
  success: 'hsl(142 76% 36%)',
  successForeground: 'hsl(210 40% 98%)',
  
  // Warning
  warning: 'hsl(38 92% 50%)',
  warningForeground: 'hsl(222.2 47.4% 11.2%)',
  
  // Info
  info: 'hsl(199 89% 48%)',
  infoForeground: 'hsl(210 40% 98%)',
  
  // Border and input
  border: 'hsl(214.3 31.8% 91.4%)',
  input: 'hsl(214.3 31.8% 91.4%)',
  ring: 'hsl(183 91% 47%)',
  
  // Scrollbar
  scrollbarThumb: '#94a3b8',
  scrollbarThumbHover: '#64748b',
  scrollbarTrack: '#f1f5f9',
};

export const DARK_THEME_TOKENS = {
  // Core colors
  background: '#0a0a0a',
  foreground: '#ededed',
  
  // Card and surfaces
  card: 'hsl(222.2 84% 4.9%)',
  cardForeground: 'hsl(210 40% 98%)',
  
  // Popover
  popover: 'hsl(222.2 84% 4.9%)',
  popoverForeground: 'hsl(210 40% 98%)',
  
  // Primary (teal - consistent)
  primary: 'hsl(183 91% 47%)',
  primaryForeground: 'hsl(222.2 47.4% 11.2%)',
  
  // Secondary
  secondary: 'hsl(217.2 32.6% 17.5%)',
  secondaryForeground: 'hsl(210 40% 98%)',
  
  // Muted
  muted: 'hsl(217.2 32.6% 17.5%)',
  mutedForeground: 'hsl(215 20.2% 65.1%)',
  
  // Accent
  accent: 'hsl(217.2 32.6% 17.5%)',
  accentForeground: 'hsl(210 40% 98%)',
  
  // Destructive
  destructive: 'hsl(0 62.8% 30.6%)',
  destructiveForeground: 'hsl(210 40% 98%)',
  
  // Success
  success: 'hsl(142 76% 36%)',
  successForeground: 'hsl(210 40% 98%)',
  
  // Warning
  warning: 'hsl(38 92% 50%)',
  warningForeground: 'hsl(222.2 47.4% 11.2%)',
  
  // Info
  info: 'hsl(199 89% 48%)',
  infoForeground: 'hsl(210 40% 98%)',
  
  // Border and input
  border: 'hsl(217.2 32.6% 17.5%)',
  input: 'hsl(217.2 32.6% 17.5%)',
  ring: 'hsl(183 91% 47%)',
  
  // Scrollbar
  scrollbarThumb: '#37b7c3',
  scrollbarThumbHover: '#2ea3ad',
  scrollbarTrack: '#1a1a1a',
};

/**
 * Chart color tokens for data visualization
 */
export const CHART_TOKENS_LIGHT = {
  chart1: 'hsl(12 76% 61%)',   // Orange
  chart2: 'hsl(197 71% 53%)',  // Blue
  chart3: 'hsl(43 74% 66%)',   // Yellow
  chart4: 'hsl(142 76% 36%)',  // Green
  chart5: 'hsl(280 85% 65%)',  // Purple
};

export const CHART_TOKENS_DARK = {
  chart1: 'hsl(12 76% 61%)',
  chart2: 'hsl(197 71% 53%)',
  chart3: 'hsl(43 74% 66%)',
  chart4: 'hsl(142 76% 36%)',
  chart5: 'hsl(280 85% 65%)',
};

export const STORAGE_KEY = 'predifi-theme-preference';
export const TRANSITION_CLASS = 'theme-transition';
export const DEFAULT_TRANSITION_DURATION = 300;

/**
 * Apply theme tokens to the document root
 * Updates all CSS custom properties for the current theme
 * 
 * @param isDark - Whether to apply dark theme
 * @param transitionDuration - Duration of CSS transition in milliseconds
 */
export function apply_theme_tokens(isDark: boolean, transitionDuration: number = DEFAULT_TRANSITION_DURATION): void {
  const root = document.documentElement;
  const tokens = isDark ? DARK_THEME_TOKENS : LIGHT_THEME_TOKENS;
  const chartTokens = isDark ? CHART_TOKENS_DARK : CHART_TOKENS_LIGHT;
  
  // Add transition class temporarily for smooth color changes
  root.classList.add(TRANSITION_CLASS);
  
  // Apply color tokens
  root.style.setProperty('--background', tokens.background);
  root.style.setProperty('--foreground', tokens.foreground);
  root.style.setProperty('--card', tokens.card);
  root.style.setProperty('--card-foreground', tokens.cardForeground);
  root.style.setProperty('--popover', tokens.popover);
  root.style.setProperty('--popover-foreground', tokens.popoverForeground);
  root.style.setProperty('--primary', tokens.primary);
  root.style.setProperty('--primary-foreground', tokens.primaryForeground);
  root.style.setProperty('--secondary', tokens.secondary);
  root.style.setProperty('--secondary-foreground', tokens.secondaryForeground);
  root.style.setProperty('--muted', tokens.muted);
  root.style.setProperty('--muted-foreground', tokens.mutedForeground);
  root.style.setProperty('--accent', tokens.accent);
  root.style.setProperty('--accent-foreground', tokens.accentForeground);
  root.style.setProperty('--destructive', tokens.destructive);
  root.style.setProperty('--destructive-foreground', tokens.destructiveForeground);
  root.style.setProperty('--success', tokens.success);
  root.style.setProperty('--success-foreground', tokens.successForeground);
  root.style.setProperty('--warning', tokens.warning);
  root.style.setProperty('--warning-foreground', tokens.warningForeground);
  root.style.setProperty('--info', tokens.info);
  root.style.setProperty('--info-foreground', tokens.infoForeground);
  root.style.setProperty('--border', tokens.border);
  root.style.setProperty('--input', tokens.input);
  root.style.setProperty('--ring', tokens.ring);
  
  // Scrollbar tokens
  root.style.setProperty('--scrollbar-thumb', tokens.scrollbarThumb);
  root.style.setProperty('--scrollbar-thumb-hover', tokens.scrollbarThumbHover);
  root.style.setProperty('--scrollbar-track', tokens.scrollbarTrack);
  
  // Chart tokens
  root.style.setProperty('--chart-1', chartTokens.chart1);
  root.style.setProperty('--chart-2', chartTokens.chart2);
  root.style.setProperty('--chart-3', chartTokens.chart3);
  root.style.setProperty('--chart-4', chartTokens.chart4);
  root.style.setProperty('--chart-5', chartTokens.chart5);
  
  // Remove transition class after animation completes
  setTimeout(() => {
    root.classList.remove(TRANSITION_CLASS);
  }, transitionDuration);
}

/**
 * Persist theme preference to localStorage
 * 
 * @param mode - Theme mode ('light', 'dark', or 'system')
 * @throws Error if localStorage is not available
 */
export function persist_theme_preference(mode: ThemeMode): void {
  if (typeof window === 'undefined') {
    console.warn('persist_theme_preference: localStorage not available');
    return;
  }
  
  try {
    const preference: ThemeConfig = {
      mode,
      preferSystemTheme: mode === 'system',
      transitionDuration: DEFAULT_TRANSITION_DURATION,
    };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(preference));
  } catch (error) {
    console.error('Failed to persist theme preference:', error);
  }
}

/**
 * Retrieve persisted theme preference from localStorage
 * 
 * @returns ThemeConfig with persisted settings or defaults
 */
export function getPersistedThemePreference(): ThemeConfig {
  if (typeof window === 'undefined') {
    return {
      mode: 'system',
      preferSystemTheme: true,
      transitionDuration: DEFAULT_TRANSITION_DURATION,
    };
  }
  
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const parsed = JSON.parse(stored) as ThemeConfig;
      return {
        mode: parsed.mode || 'system',
        preferSystemTheme: parsed.preferSystemTheme !== false,
        transitionDuration: parsed.transitionDuration || DEFAULT_TRANSITION_DURATION,
      };
    }
  } catch (error) {
    console.error('Failed to retrieve theme preference:', error);
  }
  
  return {
    mode: 'system',
    preferSystemTheme: true,
    transitionDuration: DEFAULT_TRANSITION_DURATION,
  };
}

/**
 * Detect current system color scheme preference
 * 
 * @returns 'light' or 'dark' based on system preference
 */
export function getSystemThemePreference(): 'light' | 'dark' {
  if (typeof window === 'undefined') {
    return 'light';
  }
  
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

/**
 * Get the effective theme based on mode and system preference
 * 
 * @param mode - Theme mode
 * @returns Effective theme ('light' or 'dark')
 */
export function getEffectiveTheme(mode: ThemeMode): 'light' | 'dark' {
  if (mode === 'system') {
    return getSystemThemePreference();
  }
  return mode;
}

/**
 * Toggle theme between light and dark
 * Updates DOM, applies tokens, and persists preference
 * 
 * @param currentTheme - Current theme ('light' or 'dark')
 * @returns New theme ('light' or 'dark')
 */
export function toggle_theme(currentTheme: 'light' | 'dark' = 'light'): 'light' | 'dark' {
  const newTheme = currentTheme === 'light' ? 'dark' : 'light';
  
  if (typeof window === 'undefined') {
    return newTheme;
  }
  
  const root = document.documentElement;
  
  // Update DOM class for Tailwind dark mode
  if (newTheme === 'dark') {
    root.classList.add('dark');
  } else {
    root.classList.remove('dark');
  }
  
  // Apply color tokens
  apply_theme_tokens(newTheme === 'dark', DEFAULT_TRANSITION_DURATION);
  
  // Persist preference as explicit mode (not 'system')
  persist_theme_preference(newTheme);
  
  // Dispatch custom event for other components to listen
  dispatchThemeChangeEvent(newTheme);
  
  return newTheme;
}

/**
 * Initialize theme on app load
 * Respects persisted preference or system preference
 * 
 * @returns Current effective theme
 */
export function initializeTheme(): 'light' | 'dark' {
  if (typeof window === 'undefined') {
    return 'light';
  }
  
  const preference = getPersistedThemePreference();
  const effectiveTheme = getEffectiveTheme(preference.mode);
  
  // Apply theme to DOM
  const root = document.documentElement;
  if (effectiveTheme === 'dark') {
    root.classList.add('dark');
  } else {
    root.classList.remove('dark');
  }
  
  // Apply tokens without transition on initialization
  apply_theme_tokens(effectiveTheme === 'dark', 0);
  
  return effectiveTheme;
}

/**
 * Dispatch custom event when theme changes
 * Components can listen for 'theme-change' event
 * 
 * @param newTheme - New theme
 */
export function dispatchThemeChangeEvent(newTheme: 'light' | 'dark'): void {
  if (typeof window === 'undefined') {
    return;
  }
  
  const event = new CustomEvent('theme-change', {
    detail: { theme: newTheme, isDark: newTheme === 'dark' },
  });
  
  window.dispatchEvent(event);
}

/**
 * Listen for theme changes
 * 
 * @param callback - Function to call when theme changes
 * @returns Cleanup function to remove listener
 */
export function onThemeChange(callback: (theme: 'light' | 'dark') => void): () => void {
  if (typeof window === 'undefined') {
    return () => {};
  }
  
  const handler = (event: Event) => {
    const customEvent = event as CustomEvent<{ theme: 'light' | 'dark' }>;
    callback(customEvent.detail.theme);
  };
  
  window.addEventListener('theme-change', handler);
  
  return () => {
    window.removeEventListener('theme-change', handler);
  };
}

/**
 * Watch system theme preference changes
 * 
 * @param callback - Function to call when system preference changes
 * @returns Cleanup function to remove listener
 */
export function watchSystemThemePreference(callback: (theme: 'light' | 'dark') => void): () => void {
  if (typeof window === 'undefined') {
    return () => {};
  }
  
  const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  
  const handler = (event: MediaQueryListEvent) => {
    callback(event.matches ? 'dark' : 'light');
  };
  
  // Modern way with addEventListener
  mediaQuery.addEventListener('change', handler);
  
  return () => {
    mediaQuery.removeEventListener('change', handler);
  };
}
