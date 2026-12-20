import { BrowserRouter, Route, Routes } from 'react-router-dom';
import { AppLayout } from './layout/AppLayout';

export function AppRoutes() { return <Routes><Route path="/" element={<AppLayout />} /></Routes>; }
export function App() { return <BrowserRouter><AppRoutes /></BrowserRouter>; }
