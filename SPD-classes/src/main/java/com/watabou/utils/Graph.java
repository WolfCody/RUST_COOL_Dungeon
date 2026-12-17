/*
 * Pixel Dungeon
 * Copyright (C) 2012-2015 Oleg Dolya
 *
 * Shattered Pixel Dungeon
 * Copyright (C) 2014-2026 Evan Debenham
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>
 */

package com.watabou.utils;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Arrays;
import java.util.IdentityHashMap;
import java.util.LinkedList;
import java.util.List;

public class Graph {

	private static volatile boolean available = true;
	private static final ThreadLocal<Snapshot> snapshots = new ThreadLocal<Snapshot>() {
		@Override protected Snapshot initialValue() { return new Snapshot(); }
	};

	private static final class Library {
		static final boolean loaded = load();
		private static boolean load() {
			try {
				System.loadLibrary("dungeon_android");
				return true;
			} catch (UnsatisfiedLinkError | SecurityException ignored) {
				return false;
			}
		}
	}

	private static native boolean nativeDistances(int n, int m, int focus, int[] offsets,
			int[] edges, int[] costs, int[] distances);
	// -2: unsupported input, -1: no path, otherwise number of result entries.
	private static native int nativePath(int n, int m, int from, int to, int[] offsets,
			int[] edges, int[] distances, int[] result);
	private static native int nativeHiddenDoor(int n, int m, int from, int to, boolean secrets,
			int[] offsets, int[] edges, int[] costs, int[] destinations, int[] distances);

	// Graphs are small and rebuilt often while doors change type. Reuse the
	// storage, never cache a stale adjacency list or retain a floor's rooms.
	private static final class Snapshot implements EdgeSink {
		final IdentityHashMap<Node, Integer> index = new IdentityHashMap<>();
		Node[] nodes = new Node[16];
		int[] offsets = new int[17], edges = new int[32], costs = new int[16],
				distances = new int[16], result = new int[16];
		int n, m;
		boolean inUse;

		boolean prepare(Collection<? extends Node> source, boolean weighted, Object door) {
			long totalCost = 0;
			for (Node node : source) {
				if (node == null || !node.supportsNativeGraph() || index.containsKey(node)) return false;
				if (n == nodes.length) {
					int size = n * 2;
					nodes = Arrays.copyOf(nodes, size);
					offsets = Arrays.copyOf(offsets, size + 1);
					costs = Arrays.copyOf(costs, size);
					distances = Arrays.copyOf(distances, size);
					result = Arrays.copyOf(result, size);
				}
				index.put(node, n);
				nodes[n] = node;
				n++;
			}
			for (int i = 0; i < n; i++) {
				Node node = nodes[i];
				if (weighted) {
					int cost = node.price();
					// Bound all simple paths, including one outgoing edge from
					// their last room. Leave overflow/negative weights to Java.
					if (cost < 0 || (totalCost += cost) > Integer.MAX_VALUE) return false;
					costs[i] = cost;
				} else {
					distances[i] = node.distance();
				}
				offsets[i] = m;
				if (door != null) {
					result[i] = node.countsForNativeDoorCheck() ? 1 : 0;
					if (!node.collectNativeDoorEdges(this, door)) return false;
				} else if (!node.collectNativeEdges(this)) return false;
			}
			offsets[n] = m;
			return true;
		}

		@Override
		public boolean add(Node edge, boolean conditional) {
			Integer id = index.get(edge);
			if (id == null) return false;
			if (m == edges.length) edges = Arrays.copyOf(edges, m * 2);
			edges[m++] = conditional ? ~id : id;
			return true;
		}

		void release() {
			Arrays.fill(nodes, 0, n, null);
			index.clear();
			n = m = 0;
			inUse = false;
		}
	}

	private static boolean tryDistanceMap(Collection<? extends Node> nodes, Node focus) {
		if (nodes == null || !available || !Library.loaded) return false;
		Snapshot s = snapshots.get();
		if (s.inUse) return false;
		s.inUse = true;
		try {
			if (!s.prepare(nodes, true, null)) return false;
			Integer start = s.index.get(focus);
			if (start == null || !nativeDistances(s.n, s.m, start, s.offsets,
					s.edges, s.costs, s.distances)) return false;
			for (int i = 0; i < s.n; i++) s.nodes[i].distance(s.distances[i]);
			return true;
		} catch (UnsatisfiedLinkError ignored) {
			available = false;
			return false;
		} finally {
			s.release();
		}
	}

	/**
	 * Resolve all connectivity checks for a tentatively hidden door in a single
	 * batch. -1 leaves the original Java checks in charge; 0 keeps it hidden;
	 * 1 reopens it. Successful calls publish the final distance map.
	 */
	public static int tryHiddenDoor(Collection<? extends Node> nodes, Node from, Node to,
			Object door, boolean secrets) {
		if (door == null || nodes == null || !available || !Library.loaded) return -1;
		Snapshot s = snapshots.get();
		if (s.inUse) return -1;
		s.inUse = true;
		try {
			if (!s.prepare(nodes, true, door)) return -1;
			Integer start = s.index.get(from), end = s.index.get(to);
			if (start == null || end == null) return -1;
			int answer = nativeHiddenDoor(s.n, s.m, start, end, secrets, s.offsets,
					s.edges, s.costs, s.result, s.distances);
			if (answer != 0 && answer != 1) return -1;
			for (int i = 0; i < s.n; i++) s.nodes[i].distance(s.distances[i]);
			return answer;
		} catch (UnsatisfiedLinkError ignored) {
			available = false;
			return -1;
		} finally {
			s.release();
		}
	}

	// False means unsupported; an empty result means no route (or from == to).
	private static <T extends Node> boolean tryPath(Collection<T> nodes, T from, T to, List<T> path) {
		if (nodes == null || !available || !Library.loaded) return false;
		Snapshot s = snapshots.get();
		if (s.inUse) return false;
		s.inUse = true;
		try {
			if (!s.prepare(nodes, false, null)) return false;
			Integer start = s.index.get(from), end = s.index.get(to);
			if (start == null || end == null) return false;
			int length = nativePath(s.n, s.m, start, end, s.offsets, s.edges, s.distances, s.result);
			if (length < -1 || length > s.n) return false;
			if (length == -1) return true;
			for (int i = 0; i < length; i++) {
				int id = s.result[i];
				if (id < 0 || id >= s.n) { path.clear(); return false; }
				// Every entry is an identity from the caller's Collection<T>.
				@SuppressWarnings("unchecked") T node = (T) s.nodes[id];
				path.add(node);
			}
			return true;
		} catch (UnsatisfiedLinkError ignored) {
			available = false;
			return false;
		} finally {
			s.release();
		}
	}


	public static <T extends Node> void setPrice( List<T> nodes, int value ) {
		for (T node : nodes) {
			node.price( value );
		}
	}
	
	public static <T extends Node> void buildDistanceMap( Collection<T> nodes, Node focus ) {
		if (!tryDistanceMap(nodes, focus)) buildDistanceMapJava(nodes, focus);
	}

	private static <T extends Node> void buildDistanceMapJava( Collection<T> nodes, Node focus ) {
		
		for (T node : nodes) {
			node.distance( Integer.MAX_VALUE );
		}
		
		LinkedList<Node> queue = new LinkedList<>();
		
		focus.distance( 0 );
		queue.add( focus );
		
		while (!queue.isEmpty()) {
			
			Node node = queue.poll();
			int distance = node.distance();
			int price = node.price();
			
			for (Node edge : node.edges()) {
				if (edge.distance() > distance + price) {
					queue.add( edge );
					edge.distance( distance + price );
				}
			}
		}
	}
	
	public static <T extends Node> List<T> buildPath( Collection<T> nodes, T from, T to ) {
		if (from == to) return new ArrayList<>();
		List<T> path = new ArrayList<>();
		if (tryPath(nodes, from, to, path)) return path.isEmpty() ? null : path;
		return buildPathJava(nodes, from, to);
	}

	@SuppressWarnings("unchecked")
	private static <T extends Node> List<T> buildPathJava( Collection<T> nodes, T from, T to ) {
		
		List<T> path = new ArrayList<>();
		
		T room = from;
		while (room != to) {
			
			int min = room.distance();
			T next = null;
			
			Collection<? extends Node> edges = room.edges();
			
			for (Node edge : edges) {
				
				int distance = edge.distance();
				if (distance < min) {
					min = distance;
					next = (T)edge;
				}
			}
			
			if (next == null) {
				return null;
			}
			
			path.add( next );
			room = next;
		}
		
		return path;
	}
	
	/** Ordered edge collector; false rejects an unsupported graph. */
	public interface EdgeSink {
		boolean add(Node edge, boolean conditional);
		default boolean add(Node edge) { return add(edge, false); }
	}

	public interface Node {
		
		int distance();
		void distance( int value );
		
		int price();
		void price( int value );
		
		Collection<? extends Node> edges();

		/** Only opt in for stable, side-effect-free accessors and a closed graph. */
		default boolean supportsNativeGraph() { return false; }

		default boolean collectNativeEdges(EdgeSink sink) {
			for (Node edge : edges()) if (!sink.add(edge)) return false;
			return true;
		}

		default boolean collectNativeDoorEdges(EdgeSink sink, Object door) { return false; }
		default boolean countsForNativeDoorCheck() { return false; }
		
	}
}
