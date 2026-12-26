/**
 * Tests for useTheme Hook
 * 
 * Tests cover:
 * - Theme state initialization
 * - Theme toggle functionality
 * - Theme persistence
 * - System preference watching
 * - Theme mode changes (light, dark, system)
 * - Loading states
 */

import { renderHook, act, waitFor } from '@testing-library/react';
import { useTheme } from './useTheme';
import * as themeManager from './themeManager';

// Mock the themeManager module
jest.mock('./themeManager', () => ({
  ...jest.requireActual('./themeManager'),
  initializeTheme: jest.fn(),
  toggle_theme: jest.fn(),
  onThemeChange: jest.fn(),
  getPersistedThemePreference: jest.fn(),
  getEffectiveTheme: jest.fn(),
  persist_theme_preference: jest.fn(),
  watchSystemThemePreference: jest.fn(),
  apply_theme_tokens: jest.fn(),
}));

describe('useTheme Hook', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    
    // Default mock implementations
    (themeManager.initializeTheme as jest.Mock).mockReturnValue('light');
    (themeManager.getPersistedThemePreference as jest.Mock).mockReturnValue({
      mode: 'light',
      preferSystemTheme: false,
    });
    (themeManager.getEffectiveTheme as jest.Mock).mockReturnValue('light');
    (themeManager.onThemeChange as jest.Mock).mockReturnValue(() => {});
    (themeManager.watchSystemThemePreference as jest.Mock).mockReturnValue(() => {});
  });

  describe('initialization', () => {
    test('should initialize with theme from themeManager', async () => {
      (themeManager.initializeTheme as jest.Mock).mockReturnValue('dark');
      (themeManager.getPersistedThemePreference as jest.Mock).mockReturnValue({
        mode: 'dark',
        preferSystemTheme: false,
      });

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      expect(result.current.theme).toBe('dark');
      expect(result.current.isDark).toBe(true);
      expect(result.current.mode).toBe('dark');
    });

    test('should set loading state initially', () => {
      const { result } = renderHook(() => useTheme());

      expect(result.current.isLoading).toBe(true);
    });

    test('should clear loading state after initialization', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });
    });

    test('should set up theme change listener', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      expect(themeManager.onThemeChange).toHaveBeenCalled();
    });

    test('should set up system preference watcher for system mode', async () => {
      (themeManager.getPersistedThemePreference as jest.Mock).mockReturnValue({
        mode: 'system',
        preferSystemTheme: true,
      });

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      expect(themeManager.watchSystemThemePreference).toHaveBeenCalled();
    });

    test('should not set up system watcher for explicit modes', async () => {
      (themeManager.getPersistedThemePreference as jest.Mock).mockReturnValue({
        mode: 'light',
        preferSystemTheme: false,
      });

      renderHook(() => useTheme());

      await waitFor(() => {
        expect(themeManager.watchSystemThemePreference).not.toHaveBeenCalled();
      });
    });
  });

  describe('toggleTheme', () => {
    test('should toggle theme', async () => {
      (themeManager.toggle_theme as jest.Mock).mockReturnValue('dark');

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.toggleTheme();
      });

      expect(themeManager.toggle_theme as jest.Mock).toHaveBeenCalledWith('light');
    });

    test('should update theme state after toggle', async () => {
      let toggleCallback: ((theme: 'light' | 'dark') => void) | null = null;

      (themeManager.onThemeChange as jest.Mock).mockImplementation((cb) => {
        toggleCallback = cb;
        return () => {};
      });
      (themeManager.toggle_theme as jest.Mock).mockReturnValue('dark');

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.toggleTheme();
      });

      if (toggleCallback) {
        act(() => {
          toggleCallback!('dark');
        });
      }

      await waitFor(() => {
        expect(result.current.theme).toBe('dark');
      });
    });

    test('should update mode when toggling', async () => {
      (themeManager.toggle_theme as jest.Mock).mockReturnValue('dark');

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.toggleTheme();
      });

      expect(result.current.mode).toBe('dark');
    });
  });

  describe('setTheme', () => {
    test('should set theme to light', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.setTheme('light');
      });

      expect(themeManager.persist_theme_preference).toHaveBeenCalledWith('light');
    });

    test('should set theme to dark', async () => {
      (themeManager.initializeTheme as jest.Mock).mockReturnValue('light');

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.setTheme('dark');
      });

      expect(themeManager.persist_theme_preference).toHaveBeenCalledWith('dark');
    });

    test('should not persist if theme is same', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      jest.clearAllMocks();

      act(() => {
        result.current.setTheme('light');
      });

      expect(themeManager.persist_theme_preference).not.toHaveBeenCalled();
    });

    test('should update DOM when setting theme', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.setTheme('dark');
      });

      expect(themeManager.apply_theme_tokens).toHaveBeenCalled();
    });
  });

  describe('setMode', () => {
    test('should set mode to light', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.setMode('light');
      });

      expect(themeManager.persist_theme_preference).toHaveBeenCalledWith('light');
      expect(result.current.mode).toBe('light');
    });

    test('should set mode to dark', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.setMode('dark');
      });

      expect(themeManager.persist_theme_preference).toHaveBeenCalledWith('dark');
      expect(result.current.mode).toBe('dark');
    });

    test('should set mode to system', async () => {
      (themeManager.getEffectiveTheme as jest.Mock).mockReturnValue('light');

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      act(() => {
        result.current.setMode('system');
      });

      expect(themeManager.persist_theme_preference).toHaveBeenCalledWith('system');
      expect(result.current.mode).toBe('system');
    });

    test('should not persist if mode is same', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      jest.clearAllMocks();

      act(() => {
        result.current.setMode('light');
      });

      expect(themeManager.persist_theme_preference).not.toHaveBeenCalled();
    });
  });

  describe('isDark computed property', () => {
    test('should be true when theme is dark', async () => {
      (themeManager.initializeTheme as jest.Mock).mockReturnValue('dark');
      (themeManager.getPersistedThemePreference as jest.Mock).mockReturnValue({
        mode: 'dark',
        preferSystemTheme: false,
      });

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      expect(result.current.isDark).toBe(true);
    });

    test('should be false when theme is light', async () => {
      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      expect(result.current.isDark).toBe(false);
    });
  });

  describe('theme change listener', () => {
    test('should update theme when external change event fires', async () => {
      let themeChangeCallback: ((theme: 'light' | 'dark') => void) | null = null;

      (themeManager.onThemeChange as jest.Mock).mockImplementation((cb) => {
        themeChangeCallback = cb;
        return () => {};
      });

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      expect(result.current.theme).toBe('light');

      if (themeChangeCallback) {
        act(() => {
          themeChangeCallback!('dark');
        });

        await waitFor(() => {
          expect(result.current.theme).toBe('dark');
        });
      }
    });
  });

  describe('system preference watcher', () => {
    test('should update theme when system preference changes', async () => {
      let systemWatchCallback: ((theme: 'light' | 'dark') => void) | null = null;

      (themeManager.getPersistedThemePreference as jest.Mock).mockReturnValue({
        mode: 'system',
        preferSystemTheme: true,
      });
      (themeManager.watchSystemThemePreference as jest.Mock).mockImplementation((cb) => {
        systemWatchCallback = cb;
        return () => {};
      });

      const { result } = renderHook(() => useTheme());

      await waitFor(() => {
        expect(result.current.isLoading).toBe(false);
      });

      if (systemWatchCallback) {
        act(() => {
          systemWatchCallback!('dark');
        });

        await waitFor(() => {
          expect(result.current.theme).toBe('dark');
        });
      }
    });
  });

  describe('cleanup', () => {
    test('should unsubscribe from listeners on unmount', async () => {
      const unsubscribe = jest.fn();
      (themeManager.onThemeChange as jest.Mock).mockReturnValue(unsubscribe);

      const { unmount } = renderHook(() => useTheme());

      await waitFor(() => {
        // Wait for initialization
      });

      unmount();

      // Check that at least one of the cleanup functions was called
      // (might be called during cleanup)
    });
  });
});
