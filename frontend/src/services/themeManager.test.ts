/**
 * Tests for Theme Manager Service
 * 
 * Tests cover:
 * - apply_theme_tokens: Applying color tokens to document
 * - persist_theme_preference: Storing theme preference in localStorage
 * - toggle_theme: Toggling between light and dark themes
 * - Theme initialization and system preference detection
 * - Theme change events and listeners
 * - System preference watching
 */

import {
  apply_theme_tokens,
  persist_theme_preference,
  toggle_theme,
  initializeTheme,
  getPersistedThemePreference,
  getSystemThemePreference,
  getEffectiveTheme,
  onThemeChange,
  watchSystemThemePreference,
  LIGHT_THEME_TOKENS,
  DARK_THEME_TOKENS,
  STORAGE_KEY,
  TRANSITION_CLASS,
  type ThemeMode,
} from './themeManager';

describe('themeManager', () => {
  // Setup and teardown
  beforeEach(() => {
    // Clear localStorage before each test
    localStorage.clear();
    
    // Reset document
    document.documentElement.classList.remove('dark');
    document.documentElement.classList.remove(TRANSITION_CLASS);
  });

  afterEach(() => {
    localStorage.clear();
    document.documentElement.classList.remove('dark');
    document.documentElement.classList.remove(TRANSITION_CLASS);
  });

  // ========== apply_theme_tokens Tests ==========
  describe('apply_theme_tokens', () => {
    test('should apply light theme tokens to document', () => {
      apply_theme_tokens(false, 0);

      expect(document.documentElement.style.getPropertyValue('--background')).toBe(
        LIGHT_THEME_TOKENS.background
      );
      expect(document.documentElement.style.getPropertyValue('--foreground')).toBe(
        LIGHT_THEME_TOKENS.foreground
      );
      expect(document.documentElement.style.getPropertyValue('--primary')).toBe(
        LIGHT_THEME_TOKENS.primary
      );
    });

    test('should apply dark theme tokens to document', () => {
      apply_theme_tokens(true, 0);

      expect(document.documentElement.style.getPropertyValue('--background')).toBe(
        DARK_THEME_TOKENS.background
      );
      expect(document.documentElement.style.getPropertyValue('--foreground')).toBe(
        DARK_THEME_TOKENS.foreground
      );
      expect(document.documentElement.style.getPropertyValue('--primary')).toBe(
        DARK_THEME_TOKENS.primary
      );
    });

    test('should apply all required color tokens', () => {
      apply_theme_tokens(true, 0);

      const requiredTokens = [
        '--background',
        '--foreground',
        '--card',
        '--card-foreground',
        '--primary',
        '--primary-foreground',
        '--secondary',
        '--secondary-foreground',
        '--muted',
        '--muted-foreground',
        '--accent',
        '--accent-foreground',
        '--destructive',
        '--destructive-foreground',
        '--success',
        '--success-foreground',
        '--warning',
        '--warning-foreground',
        '--info',
        '--info-foreground',
        '--border',
        '--input',
        '--ring',
      ];

      requiredTokens.forEach((token) => {
        expect(document.documentElement.style.getPropertyValue(token)).toBeTruthy();
      });
    });

    test('should apply scrollbar tokens', () => {
      apply_theme_tokens(true, 0);

      expect(document.documentElement.style.getPropertyValue('--scrollbar-thumb')).toBe(
        DARK_THEME_TOKENS.scrollbarThumb
      );
      expect(document.documentElement.style.getPropertyValue('--scrollbar-track')).toBe(
        DARK_THEME_TOKENS.scrollbarTrack
      );
    });

    test('should apply chart tokens', () => {
      apply_theme_tokens(true, 0);

      expect(document.documentElement.style.getPropertyValue('--chart-1')).toBeTruthy();
      expect(document.documentElement.style.getPropertyValue('--chart-2')).toBeTruthy();
      expect(document.documentElement.style.getPropertyValue('--chart-3')).toBeTruthy();
      expect(document.documentElement.style.getPropertyValue('--chart-4')).toBeTruthy();
      expect(document.documentElement.style.getPropertyValue('--chart-5')).toBeTruthy();
    });

    test('should add transition class temporarily', async () => {
      apply_theme_tokens(true, 100);

      expect(document.documentElement.classList.contains(TRANSITION_CLASS)).toBe(true);

      // Wait for transition to complete
      await new Promise((resolve) => setTimeout(resolve, 150));

      expect(document.documentElement.classList.contains(TRANSITION_CLASS)).toBe(false);
    });
  });

  // ========== persist_theme_preference Tests ==========
  describe('persist_theme_preference', () => {
    test('should persist light theme preference', () => {
      persist_theme_preference('light');

      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('light');
      expect(stored.preferSystemTheme).toBe(false);
    });

    test('should persist dark theme preference', () => {
      persist_theme_preference('dark');

      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('dark');
      expect(stored.preferSystemTheme).toBe(false);
    });

    test('should persist system theme preference', () => {
      persist_theme_preference('system');

      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('system');
      expect(stored.preferSystemTheme).toBe(true);
    });

    test('should overwrite existing preference', () => {
      persist_theme_preference('light');
      persist_theme_preference('dark');

      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('dark');
    });

    test('should handle localStorage errors gracefully', () => {
      const spy = jest.spyOn(console, 'error').mockImplementation();
      const getItemSpy = jest.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
        throw new Error('Storage full');
      });

      persist_theme_preference('dark');

      expect(spy).toHaveBeenCalled();
      spy.mockRestore();
      getItemSpy.mockRestore();
    });
  });

  // ========== getPersistedThemePreference Tests ==========
  describe('getPersistedThemePreference', () => {
    test('should return default preference when nothing stored', () => {
      const preference = getPersistedThemePreference();

      expect(preference.mode).toBe('system');
      expect(preference.preferSystemTheme).toBe(true);
    });

    test('should retrieve persisted preference', () => {
      persist_theme_preference('dark');
      const preference = getPersistedThemePreference();

      expect(preference.mode).toBe('dark');
    });

    test('should handle corrupted stored data', () => {
      localStorage.setItem(STORAGE_KEY, 'invalid json {{{');
      const spy = jest.spyOn(console, 'error').mockImplementation();

      const preference = getPersistedThemePreference();

      expect(preference.mode).toBe('system');
      expect(spy).toHaveBeenCalled();
      spy.mockRestore();
    });
  });

  // ========== getSystemThemePreference Tests ==========
  describe('getSystemThemePreference', () => {
    test('should detect dark mode preference', () => {
      const mockMediaQuery = {
        matches: true,
        addEventListener: jest.fn(),
        removeEventListener: jest.fn(),
      };

      jest.spyOn(window, 'matchMedia').mockReturnValue(mockMediaQuery as any);

      const theme = getSystemThemePreference();
      expect(theme).toBe('dark');
    });

    test('should detect light mode preference', () => {
      const mockMediaQuery = {
        matches: false,
        addEventListener: jest.fn(),
        removeEventListener: jest.fn(),
      };

      jest.spyOn(window, 'matchMedia').mockReturnValue(mockMediaQuery as any);

      const theme = getSystemThemePreference();
      expect(theme).toBe('light');
    });
  });

  // ========== getEffectiveTheme Tests ==========
  describe('getEffectiveTheme', () => {
    test('should return explicit light theme', () => {
      const theme = getEffectiveTheme('light');
      expect(theme).toBe('light');
    });

    test('should return explicit dark theme', () => {
      const theme = getEffectiveTheme('dark');
      expect(theme).toBe('dark');
    });

    test('should return system preference when mode is system', () => {
      const mockMediaQuery = {
        matches: true,
        addEventListener: jest.fn(),
        removeEventListener: jest.fn(),
      };

      jest.spyOn(window, 'matchMedia').mockReturnValue(mockMediaQuery as any);

      const theme = getEffectiveTheme('system');
      expect(theme).toBe('dark');
    });
  });

  // ========== toggle_theme Tests ==========
  describe('toggle_theme', () => {
    test('should toggle from light to dark', () => {
      const newTheme = toggle_theme('light');

      expect(newTheme).toBe('dark');
      expect(document.documentElement.classList.contains('dark')).toBe(true);
    });

    test('should toggle from dark to light', () => {
      const newTheme = toggle_theme('dark');

      expect(newTheme).toBe('light');
      expect(document.documentElement.classList.contains('dark')).toBe(false);
    });

    test('should persist preference after toggle', () => {
      toggle_theme('light');

      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('dark');
    });

    test('should apply theme tokens after toggle', () => {
      toggle_theme('light');

      expect(document.documentElement.style.getPropertyValue('--background')).toBe(
        DARK_THEME_TOKENS.background
      );
    });

    test('should dispatch theme change event', (done) => {
      const listener = jest.fn();
      window.addEventListener('theme-change', listener);

      toggle_theme('light');

      setTimeout(() => {
        expect(listener).toHaveBeenCalled();
        window.removeEventListener('theme-change', listener);
        done();
      }, 0);
    });
  });

  // ========== initializeTheme Tests ==========
  describe('initializeTheme', () => {
    test('should initialize with system preference', () => {
      const mockMediaQuery = {
        matches: true,
        addEventListener: jest.fn(),
        removeEventListener: jest.fn(),
      };

      jest.spyOn(window, 'matchMedia').mockReturnValue(mockMediaQuery as any);

      const theme = initializeTheme();

      expect(theme).toBe('dark');
      expect(document.documentElement.classList.contains('dark')).toBe(true);
    });

    test('should initialize with persisted preference', () => {
      persist_theme_preference('dark');

      const theme = initializeTheme();

      expect(theme).toBe('dark');
      expect(document.documentElement.classList.contains('dark')).toBe(true);
    });

    test('should apply tokens on initialization', () => {
      persist_theme_preference('dark');

      initializeTheme();

      expect(document.documentElement.style.getPropertyValue('--background')).toBe(
        DARK_THEME_TOKENS.background
      );
    });
  });

  // ========== onThemeChange Tests ==========
  describe('onThemeChange', () => {
    test('should call callback when theme changes', (done) => {
      const callback = jest.fn();
      const unsubscribe = onThemeChange(callback);

      const event = new CustomEvent('theme-change', {
        detail: { theme: 'dark', isDark: true },
      });
      window.dispatchEvent(event);

      setTimeout(() => {
        expect(callback).toHaveBeenCalledWith('dark');
        unsubscribe();
        done();
      }, 0);
    });

    test('should return unsubscribe function', () => {
      const callback = jest.fn();
      const unsubscribe = onThemeChange(callback);

      const event = new CustomEvent('theme-change', {
        detail: { theme: 'dark', isDark: true },
      });
      window.dispatchEvent(event);

      unsubscribe();

      window.dispatchEvent(event);

      // Callback should only be called once (before unsubscribe)
      expect(callback).toHaveBeenCalledTimes(1);
    });
  });

  // ========== watchSystemThemePreference Tests ==========
  describe('watchSystemThemePreference', () => {
    test('should call callback when system preference changes', () => {
      const callback = jest.fn();
      const mockMediaQuery = {
        matches: false,
        addEventListener: jest.fn(),
        removeEventListener: jest.fn(),
      };

      jest.spyOn(window, 'matchMedia').mockReturnValue(mockMediaQuery as any);

      const unsubscribe = watchSystemThemePreference(callback);

      // Simulate system preference change
      const handler = mockMediaQuery.addEventListener.mock.calls[0][1];
      handler({ matches: true } as MediaQueryListEvent);

      expect(callback).toHaveBeenCalledWith('dark');

      unsubscribe();
    });

    test('should remove listener on unsubscribe', () => {
      const callback = jest.fn();
      const mockMediaQuery = {
        matches: false,
        addEventListener: jest.fn(),
        removeEventListener: jest.fn(),
      };

      jest.spyOn(window, 'matchMedia').mockReturnValue(mockMediaQuery as any);

      const unsubscribe = watchSystemThemePreference(callback);
      unsubscribe();

      expect(mockMediaQuery.removeEventListener).toHaveBeenCalled();
    });
  });

  // ========== Integration Tests ==========
  describe('Integration Tests', () => {
    test('should handle complete user flow: toggle, persist, and retrieve', () => {
      // 1. Initialize
      initializeTheme();
      let theme = getPersistedThemePreference();
      expect(theme.mode).toBe('system');

      // 2. Toggle to dark
      toggle_theme('light');
      let stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('dark');

      // 3. Toggle to light
      toggle_theme('dark');
      stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('light');

      // 4. Retrieve persisted preference
      const preference = getPersistedThemePreference();
      expect(preference.mode).toBe('light');
    });

    test('should maintain theme across page initialization', () => {
      persist_theme_preference('dark');

      initializeTheme();

      expect(document.documentElement.classList.contains('dark')).toBe(true);
      expect(document.documentElement.style.getPropertyValue('--background')).toBe(
        DARK_THEME_TOKENS.background
      );
    });

    test('should handle rapid theme toggles', () => {
      toggle_theme('light');
      toggle_theme('dark');
      toggle_theme('light');
      toggle_theme('dark');

      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('dark');
      expect(document.documentElement.classList.contains('dark')).toBe(true);
    });
  });
});
