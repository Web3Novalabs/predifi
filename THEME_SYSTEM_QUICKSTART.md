# Dark Theme System - Quick Start Guide

## Installation

The theme system is already integrated into the PrediFi frontend. No additional installation needed!

## Basic Usage

### 1. Add Theme Toggle to Your Component

```typescript
import { ThemeToggle } from '@/components/ThemeToggle';

export function Header() {
  return (
    <header className="flex justify-between items-center p-4">
      <h1>PrediFi</h1>
      <ThemeToggle />
    </header>
  );
}
```

### 2. Access Theme in Your Component

```typescript
'use client';

import { useThemeContext } from '@/components/providers/ThemeProvider';

export function Dashboard() {
  const { isDark, theme, toggleTheme } = useThemeContext();
  
  return (
    <div className={isDark ? 'bg-gray-900' : 'bg-white'}>
      <p>Current theme: {theme}</p>
      <button onClick={toggleTheme}>
        Toggle Theme
      </button>
    </div>
  );
}
```

### 3. Full Settings Panel

```typescript
import { ThemeSettings } from '@/components/ThemeSettings';

export function SettingsPage() {
  return (
    <div className="p-8">
      <ThemeSettings title="Appearance" />
    </div>
  );
}
```

---

## Common Patterns

### Pattern 1: Conditional Styling Based on Theme

```typescript
const { isDark } = useThemeContext();

return (
  <div className={`
    px-4 py-2 rounded-lg
    ${isDark 
      ? 'bg-gray-800 text-white' 
      : 'bg-white text-gray-900'
    }
  `}>
    Content
  </div>
);
```

### Pattern 2: Theme-Aware Icons

```typescript
const { isDark } = useThemeContext();

return (
  <svg className={isDark ? 'text-white' : 'text-black'}>
    {/* SVG content */}
  </svg>
);
```

### Pattern 3: Listen for Theme Changes

```typescript
import { onThemeChange } from '@/services/themeManager';

useEffect(() => {
  const unsubscribe = onThemeChange((newTheme) => {
    console.log('Theme changed to:', newTheme);
    // Update component state if needed
  });

  return unsubscribe; // Cleanup on unmount
}, []);
```

### Pattern 4: Theme Mode Selection

```typescript
const { mode, setMode } = useThemeContext();

return (
  <div className="space-y-2">
    <button onClick={() => setMode('light')}>Light</button>
    <button onClick={() => setMode('dark')}>Dark</button>
    <button onClick={() => setMode('system')}>System</button>
    <p>Current mode: {mode}</p>
  </div>
);
```

---

## Component Integration Examples

### Example: Custom Button with Theme Support

```typescript
interface ButtonProps {
  variant?: 'primary' | 'secondary';
  children: React.ReactNode;
  onClick?: () => void;
}

export function ThemedButton({ 
  variant = 'primary', 
  children, 
  onClick 
}: ButtonProps) {
  const { isDark } = useThemeContext();
  
  const baseClasses = 'px-4 py-2 rounded-lg font-semibold transition-colors';
  
  const variantClasses = {
    primary: isDark
      ? 'bg-teal-600 text-white hover:bg-teal-700'
      : 'bg-teal-500 text-white hover:bg-teal-600',
    secondary: isDark
      ? 'bg-gray-700 text-gray-100 hover:bg-gray-600'
      : 'bg-gray-200 text-gray-900 hover:bg-gray-300',
  };
  
  return (
    <button 
      className={`${baseClasses} ${variantClasses[variant]}`}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
```

### Example: Card Component

```typescript
interface CardProps {
  title: string;
  children: React.ReactNode;
}

export function Card({ title, children }: CardProps) {
  const { isDark } = useThemeContext();
  
  return (
    <div className={`
      p-6 rounded-lg border
      ${isDark 
        ? 'bg-gray-800 border-gray-700 text-white' 
        : 'bg-white border-gray-200 text-gray-900'
      }
    `}>
      <h3 className="text-lg font-semibold mb-4">{title}</h3>
      {children}
    </div>
  );
}
```

---

## Styling with Tailwind CSS

The theme system uses Tailwind's dark mode support. Use the `dark:` prefix:

```typescript
export function ThemedText() {
  return (
    <p className="text-gray-900 dark:text-white">
      Text that adapts to theme
    </p>
  );
}
```

**Available Tailwind Dark Classes**:
- `dark:bg-*` - Background colors
- `dark:text-*` - Text colors
- `dark:border-*` - Border colors
- `dark:hover:*` - Hover states
- `dark:focus:*` - Focus states

---

## CSS Custom Properties

Access theme tokens directly with CSS variables:

```css
.my-component {
  background: var(--background);
  color: var(--foreground);
  border-color: var(--border);
}

.my-button {
  background: var(--primary);
  color: var(--primary-foreground);
}

.my-scrollbar {
  scrollbar-color: var(--scrollbar-thumb) var(--scrollbar-track);
}
```

**Available CSS Variables**:
- `--background` / `--foreground`
- `--card` / `--card-foreground`
- `--primary` / `--primary-foreground`
- `--secondary` / `--secondary-foreground`
- `--muted` / `--muted-foreground`
- `--accent` / `--accent-foreground`
- `--destructive` / `--destructive-foreground`
- `--success` / `--success-foreground`
- `--warning` / `--warning-foreground`
- `--info` / `--info-foreground`
- `--border` / `--input` / `--ring`
- `--chart-1` through `--chart-5`

---

## API Reference

### useThemeContext()

```typescript
interface UseThemeReturn {
  theme: 'light' | 'dark';           // Current theme
  mode: 'light' | 'dark' | 'system'; // Current mode
  isDark: boolean;                    // Computed property
  toggleTheme: () => void;            // Toggle function
  setTheme: (theme: 'light' | 'dark') => void;
  setMode: (mode: ThemeMode) => void;
  isLoading: boolean;                 // During initialization
}
```

### ThemeToggle Props

```typescript
interface ThemeToggleProps {
  className?: string;      // CSS classes
  variant?: 'default' | 'outline' | 'ghost';
  size?: 'sm' | 'md' | 'lg';
  showLabel?: boolean;     // Show text label
  label?: string;          // Custom label
}
```

### ThemeSettings Props

```typescript
interface ThemeSettingsProps {
  title?: string;          // Section title
  className?: string;      // CSS classes
}
```

---

## Testing Components with Themes

### Mock Theme in Tests

```typescript
import { renderHook, act } from '@testing-library/react';
import { useThemeContext } from '@/components/providers/ThemeProvider';

test('component works in dark mode', () => {
  // Manually set dark mode for testing
  document.documentElement.classList.add('dark');
  
  const { getByText } = render(<MyComponent />);
  expect(getByText('content')).toBeInTheDocument();
  
  // Cleanup
  document.documentElement.classList.remove('dark');
});
```

### Render with ThemeProvider

```typescript
import { ThemeProvider } from '@/components/providers/ThemeProvider';

function renderWithTheme(component: React.ReactElement) {
  return render(
    <ThemeProvider>
      {component}
    </ThemeProvider>
  );
}

test('component with theme', () => {
  const { getByText } = renderWithTheme(<MyComponent />);
  expect(getByText('content')).toBeInTheDocument();
});
```

---

## Troubleshooting

### Q: Theme not applying to my component?
**A**: Make sure your component is wrapped by `ThemeProvider` in the layout. Check that you're using `useThemeContext()` or Tailwind's `dark:` classes.

### Q: Flash of wrong theme on page load?
**A**: This is expected for a few milliseconds. The theme is applied before the first render, so it should be minimal.

### Q: Can I use theme outside React?
**A**: Yes! Use the core service functions:
```typescript
import { toggle_theme, apply_theme_tokens } from '@/services/themeManager';

toggle_theme('light'); // Works anywhere
```

### Q: How do I customize the colors?
**A**: Edit the token definitions in `/frontend/src/services/themeManager.ts`:
```typescript
export const LIGHT_THEME_TOKENS = {
  primary: 'hsl(YOUR_COLOR)',
  // ...
};
```

### Q: Can I use theme variables in JavaScript?
**A**: Yes:
```typescript
const bgColor = getComputedStyle(document.documentElement)
  .getPropertyValue('--background')
  .trim();
```

---

## Best Practices

1. **Always use `useThemeContext()` within components**, not direct CSS
2. **Prefer Tailwind's `dark:` classes** over manual theme checks
3. **Test components in both themes** to ensure good UX
4. **Keep theme-independent logic separate** from theme concerns
5. **Use CSS variables for reusable color logic** in stylesheets
6. **Don't block on theme initialization** - let `isLoading` handle it

---

## Performance Tips

1. **Memoize theme-dependent computations**:
   ```typescript
   const memoizedClasses = useMemo(() => ({
     container: isDark ? 'dark-styles' : 'light-styles'
   }), [isDark]);
   ```

2. **Avoid unnecessary re-renders**:
   ```typescript
   const ThemedComponent = React.memo(({ isDark }) => (
     <div className={isDark ? 'dark' : 'light'}>Content</div>
   ));
   ```

3. **Use Tailwind utility classes** instead of computed values when possible

---

## Resources

- Full Specification: `THEME_SYSTEM_SPEC.md`
- Implementation Details: `THEME_SYSTEM_PR.md`
- Service Code: `/frontend/src/services/themeManager.ts`
- React Hook: `/frontend/src/services/useTheme.ts`
- Components: `/frontend/src/components/Theme*.tsx`

---

## Support

For issues or feature requests related to the theme system, refer to:
- Specification: `THEME_SYSTEM_SPEC.md`
- Component Tests: `/frontend/src/**/*.test.ts`
- Example Usage: This guide

Happy theming! 🎨
