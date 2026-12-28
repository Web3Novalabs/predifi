/**
 * ThemeProvider
 * 
 * React context provider for global theme state management
 * Wraps the application to provide theme functionality to all components
 */

'use client';

import React, { createContext, useContext } from 'react';
import { useTheme, type UseThemeReturn } from '@/services/useTheme';

const ThemeContext = createContext<UseThemeReturn | undefined>(undefined);

export interface ThemeProviderProps {
  children: React.ReactNode;
}

/**
 * ThemeProvider Component
 * Provides theme state to all descendant components
 */
export function ThemeProvider({ children }: ThemeProviderProps) {
  const themeState = useTheme();

  return (
    <ThemeContext.Provider value={themeState}>
      {children}
    </ThemeContext.Provider>
  );
}

/**
 * useThemeContext Hook
 * Access theme state from any component within ThemeProvider
 * 
 * @returns Theme state and functions
 * @throws Error if used outside ThemeProvider
 */
export function useThemeContext(): UseThemeReturn {
  const context = useContext(ThemeContext);
  
  if (context === undefined) {
    throw new Error('useThemeContext must be used within ThemeProvider');
  }
  
  return context;
}
