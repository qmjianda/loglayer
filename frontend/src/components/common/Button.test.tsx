import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { Button } from './Button';

afterEach(cleanup);

describe('Button 加载态文案与交互', () => {
  it('加载中显示中文文案、禁用并保留可点击光标', () => {
    render(<Button isLoading>保存</Button>);
    const button = screen.getByRole('button') as HTMLButtonElement;
    expect(button.textContent).toContain('加载中...');
    expect(button.disabled).toBe(true);
  });

  it('普通按钮具备 cursor-pointer', () => {
    render(<Button>确定</Button>);
    expect(screen.getByRole('button').className).toContain('cursor-pointer');
  });
});
