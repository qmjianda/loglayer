import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { HelpPanel } from './HelpPanel';

describe('HelpPanel', () => {
  it('展示首发版本的实际运行方式与数据位置', () => {
    render(<HelpPanel />);

    expect(screen.getByText('LogLayer 使用手册')).toBeTruthy();
    expect(screen.getByText(`LogLayer v${__APP_VERSION__} · 本地服务模式`)).toBeTruthy();
    expect(screen.getByText(/\.loglayer\/workspace\.db/)).toBeTruthy();
    expect(screen.getByText(/\.loglayer\/cache\.db/)).toBeTruthy();
    expect(screen.getByText(/约每 1.2 秒检查一次变化/)).toBeTruthy();
    expect(screen.getByText(/服务与 API/)).toBeTruthy();
  });

  it('帮助文档与当前行为一致：TRACE 等级、访问控制与自动换行限制', () => {
    const { container } = render(<HelpPanel />);
    const text = container.textContent || '';

    expect(text).toContain('INFO、WARN、ERROR、DEBUG、TRACE、FATAL');
    expect(text).not.toContain('当前版本没有用户认证');
    expect(text).toContain('--token');
    expect(text).toContain('--read-only');
    expect(text).toContain('--allowed-root');
    expect(text).toMatch(/自动换行[^。]*暂不可用/);
  });
});
