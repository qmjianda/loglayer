/**
 * Input - Reusable input component
 */

import React, { forwardRef } from 'react';
import { TOKENS } from '../../styles/tokens';

export interface InputProps extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'size'> {
  variant?: 'default' | 'error' | 'success';
  size?: 'sm' | 'md' | 'lg';
  leftIcon?: React.ReactNode;
  rightIcon?: React.ReactNode;
  errorMessage?: string;
}

const variantStyles = {
  default: 'border-theme-default focus:border-theme-accent focus:ring-theme-accent',
  error: 'border-theme-danger focus:border-theme-danger focus:ring-theme-danger',
  success: 'border-theme-success focus:border-theme-success focus:ring-theme-success',
};

const sizeStyles = {
  sm: 'px-2 py-1 text-xs',
  md: 'px-3 py-1.5 text-sm',
  lg: 'px-4 py-2 text-base',
};

export const Input = forwardRef<HTMLInputElement, InputProps>(
  (
    {
      variant = 'default',
      size = 'md',
      leftIcon,
      rightIcon,
      errorMessage,
      className = '',
      disabled,
      ...props
    },
    ref,
  ) => {
    return (
      <div className="flex flex-col gap-1">
        <div className="relative flex items-center">
          {leftIcon && <span className="absolute left-3 text-theme-muted">{leftIcon}</span>}
          <input
            ref={ref}
            className={`
                        w-full
                        bg-theme-input
                        text-theme-primary
                        rounded
                        border
                        transition-colors duration-150
                        focus:outline-none focus:ring-2 focus:ring-offset-2 focus:ring-offset-theme-base
                        disabled:opacity-50 disabled:cursor-not-allowed
                        placeholder:text-theme-muted
                        ${variantStyles[variant]}
                        ${sizeStyles[size]}
                        ${leftIcon ? 'pl-10' : ''}
                        ${rightIcon ? 'pr-10' : ''}
                        ${className}
                    `}
            disabled={disabled}
            {...props}
          />
          {rightIcon && <span className="absolute right-3 text-theme-muted">{rightIcon}</span>}
        </div>
        {errorMessage && <span className="text-xs text-theme-danger mt-1">{errorMessage}</span>}
      </div>
    );
  },
);

Input.displayName = 'Input';
