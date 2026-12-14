//go:build !windows

package main

func isReparse(string) bool { return false }
