import { createApp } from 'vue';
import App from './App.vue';
import titlecase from './lib/titlecase.js';
import './app.css';

createApp(App).directive('titlecase', titlecase).mount('#app');
