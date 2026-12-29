import { type ComponentProps, useEffect, useRef } from 'react';

import { Menu } from '../../ui';

/** The menu of the design system. Whoever opens it by keyboard stands on its first item, so that the
 * arrows work at once. */
export function KeyMenu(props: ComponentProps<typeof Menu>) {
  const place = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const menu = place.current;
    if (!menu) return;
    const follow = new MutationObserver(() => {
      const opener = menu.querySelector('[aria-expanded=true]');
      if (opener && opener === document.activeElement) {
        menu.querySelector<HTMLElement>('[role=menuitem]')?.focus();
      }
    });
    follow.observe(menu, { childList: true, subtree: true });
    return () => {
      follow.disconnect();
    };
  }, []);
  return (
    <div ref={place}>
      <Menu
        {...props}
        items={props.items.map((item) => ({
          ...item,
          onClick: () => {
            // The item goes. What it opens gives the keyboard back to where that was, so to the menu.
            place.current?.querySelector('button')?.focus();
            item.onClick?.();
          },
        }))}
      />
    </div>
  );
}
