/**
 * useTheme Hook
 * 
 * React hook for managing theme state and providing theme toggle functionality
 * Integrates with themeManager service for persistence and DOM updates
 */

'use client';

import { useEffect, useState, useCallback } from 'react';
import {
  toggle_theme,
  initializeTheme,
  onThemeChange,
  getPersistedThemePreference,
  getEffectiveTheme,
  persist_theme_preference,
  watchSystemThemePreference,
  apply_theme_tokens,
  type ThemeMode,
  DEFAULT_TRANSITION_DURATION,
} from './themeManager';

export interface UseThemeReturn {
  theme: 'light' | 'dark';
  mode: ThemeMode;
  isDark: boolean;
  toggleTheme: () => void;
  setTheme: (theme: 'light' | 'dark') => void;
  setMode: (mode: ThemeMode) => void;
  isLoading: boolean;
}

export function useTheme(): UseThemeReturn {
  const [theme, setThemeState] = useState<'light' | 'dark'>('light');
  const [mode, setModeState] = useState<ThemeMode>('system');
  const [isLoading, setIsLoading] = useState(true);

  // Initialize theme on mount
  useEffect(() => {
    // Initialize theme from storage or system preference
    const initialTheme = initializeTheme();
    const preference = getPersistedThemePreference();
    
    setThemeState(initialTheme);
    setModeState(preference.mode);
    setIsLoading(false);

    // Listen for theme changes from other tabs/windows
    const unsubscribeThemeChange = onThemeChange((newTheme) => {
      setThemeState(newTheme);
    });

    // Watch system preference if mode is 'system'
    let unsubscribeSystemWatch: () => void = () => {};
    if (preference.mode === 'system') {
      unsubscribeSystemWatch = watchSystemThemePreference((systemTheme) => {
        setThemeState(systemTheme);
        apply_theme_tokens(systemTheme === 'dark', DEFAULT_TRANSITION_DURATION);
      });
    }

    return () => {
      unsubscribeThemeChange();
      unsubscribeSystemWatch();
    };
  }, []);

  // Toggle between light and dark theme
  const handleToggleTheme = useCallback(() => {
    const newTheme = toggle_theme(theme);
    setThemeState(newTheme);
    setModeState(newTheme); // Set explicit mode when toggling
  }, [theme]);

  // Set theme directly
  const handleSetTheme = useCallback((newTheme: 'light' | 'dark') => {
    if (newTheme === theme) return;
    
    if (typeof window === 'undefined') return;
    
    const root = document.documentElement;
    
    // Update DOM
    if (newTheme === 'dark') {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
    
    // Apply tokens
    apply_theme_tokens(newTheme === 'dark', DEFAULT_TRANSITION_DURATION);
    
    // Persist preference
    persist_theme_preference(newTheme);
    
    setThemeState(newTheme);
    setModeState(newTheme);
  }, [theme]);

  // Set theme mode (light, dark, or system)
  const handleSetMode = useCallback((newMode: ThemeMode) => {
    if (newMode === mode) return;
    
    // Persist the new mode
    persist_theme_preference(newMode);
    setModeState(newMode);
    
    // Apply effective theme based on new mode
    const effectiveTheme = getEffectiveTheme(newMode);
    setThemeState(effectiveTheme);
    
    if (typeof window === 'undefined') return;
    
    const root = document.documentElement;
    if (effectiveTheme === 'dark') {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
    
    apply_theme_tokens(effectiveTheme === 'dark', DEFAULT_TRANSITION_DURATION);
  }, [mode]);

  return {
    theme,
    mode,
    isDark: theme === 'dark',
    toggleTheme: handleToggleTheme,
    setTheme: handleSetTheme,
    setMode: handleSetMode,
    isLoading,
  };
}
