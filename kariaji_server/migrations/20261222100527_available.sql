-- Add migration script here
Alter table users add column is_available boolean default false;