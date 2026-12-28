import { type ReactNode, useEffect, useRef } from 'react';

import { en } from '../../messages/en';
import { Wordmark } from '../../ui';
import city from './city.jpg';
import './sign-in.css';

interface CardProps {
  title: string;
  text?: string;
  /** The card took the place of another one, so the focus moves to it and a screen reader says so. */
  replaced?: boolean;
  children: ReactNode;
}

/** The card over the city, for whoever is not signed in. */
export function Card({ title, text, replaced = false, children }: CardProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    document.title = en.tab(title);
    if (replaced) heading.current?.focus();
    return () => {
      document.title = en.name;
    };
  }, [title, replaced]);
  return (
    <City>
      <main className="go-panel">
        <div className="go-section">
          <Wordmark size={22} symbol />
          <h1 ref={heading} tabIndex={-1} className="ty-title-lg">
            {title}
          </h1>
          {text !== undefined && <p className="ty-ui sign-in-text">{text}</p>}
          {children}
        </div>
      </main>
    </City>
  );
}

/** The city behind the card. Alone while the page waits for the server. */
export function City({ children }: { children?: ReactNode }) {
  return (
    <div className="go sign-in">
      <img className="sign-in-city" src={city} alt="" />
      {children}
    </div>
  );
}
